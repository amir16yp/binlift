/* Four channels of sound effects and music. The waveforms and filters are this
 * program's own approximations of PICO-8's. */
#ifndef __wasm__
#include <math.h>
#endif
#include "p8.h"

#define TICK 183 /* samples to one unit of a sound's speed */
#define ECHO 732

/* A sound effect as it plays. */
typedef struct {
  int sfx; /* -1 when silent */
  int note, loop, end;
  double at, phase, detuned, noise;
  float pitch, volume; /* of the note before, for slides */
  uint32_t random;
} Voice;

typedef struct {
  Voice main, instrument;
  int music, sounding; /* whether music plays on it; the instrument's note */
  float low, echo[ECHO];
  int echo_at;
} Channel;

static Channel channels[4] = {{.main = {.sfx = -1}}, {.main = {.sfx = -1}}, {.main = {.sfx = -1}}, {.main = {.sfx = -1}}};
static int pattern = -1, music_mask;
static float fade = 1, fade_step;
int p8_muted;

static const uint8_t *sound(int n) { return &ram[0x3200 + n * 68]; }
static int note_of(int n, int i) { return sound(n)[i * 2] | sound(n)[i * 2 + 1] << 8; }

static void voice_start(Voice *v, int n, int offset, int length, uint32_t random) {
  int loop_start = sound(n)[66] & 127, loop_end = sound(n)[67];
  *v = (Voice){.sfx = n, .note = offset, .random = random, .loop = -1};
  v->end = offset + length;
  if (loop_end > loop_start) v->loop = loop_start;
  else if (loop_start) v->end = loop_start;
  if (v->end > 32) v->end = 32;
  v->pitch = note_of(n, offset) & 63;
}

static void start(int c, int n, int offset, int length, int music) {
  Channel *ch = &channels[c];
  voice_start(&ch->main, n, offset, length, 1 + c);
  ch->instrument.sfx = -1;
  ch->sounding = -1;
  ch->music = music;
}

static void play_pattern(int n) {
  pattern = n;
  for (int c = 0; c < 4; c++) {
    int b = n < 0 ? 0x40 : ram[0x3100 + n * 4 + c];
    if (!(b & 0x40)) start(c, b & 63, 0, 32, 1);
    else if (channels[c].music) channels[c].main.sfx = -1;
  }
}

static void next_pattern(void) {
  const uint8_t *m = &ram[0x3100 + pattern * 4];
  if (m[2] & 0x80) {
    play_pattern(-1);
    return;
  }
  int n = pattern + 1;
  if (m[1] & 0x80)
    for (n = pattern; n > 0 && !(ram[0x3100 + n * 4] & 0x80);) n--;
  play_pattern(n < 64 ? n : -1);
}

static float triangle(double t) { return (float)(fabs(4 * t - 2) - 1); }

static float wave(int kind, double p, Voice *v, double step, int buzz, int noiz) {
  double t = p - floor(p);
  switch (kind) {
    case 0: return buzz ? triangle(t) * 0.75f + (float)(t - 0.5) * 0.5f : triangle(t);
    case 1: {
      double peak = buzz ? 0.95 : 0.875;
      return (float)(t < peak ? t * 2 / peak - 1 : (1 - t) * 2 / (1 - peak) - 1);
    }
    case 2: return (float)(t - 0.5) * 1.3f + (buzz ? (float)(p * 2 - floor(p * 2) - 0.5) * 0.4f : 0);
    case 3: return t < (buzz ? 0.4 : 0.5) ? 0.5f : -0.5f;
    case 4: return t < (buzz ? 0.22 : 0.3) ? 0.5f : -0.5f;
    case 5: return (triangle(t) + triangle(t * 2 - floor(t * 2))) * 0.5f;
    case 6: {
      v->random = v->random * 1103515245 + 12345;
      double white = (v->random >> 16 & 1023) / 512.0 - 1;
      if (noiz) return (float)white * 0.6f;
      v->noise += (white - v->noise) * fmin(1, step * (buzz ? 12 : 6));
      return (float)v->noise;
    }
    default: {
      double q = p * (buzz ? 0.984 : 0.992);
      return (triangle(t) + triangle(q - floor(q))) * 0.5f;
    }
  }
}

/* The pitch and volume of the current note, with its effect, and step on. */
static int voice_step(Voice *v, float *pitch_out, float *volume_out) {
  int speed = sound(v->sfx)[65] ? sound(v->sfx)[65] : 1;
  int word = note_of(v->sfx, v->note & 31);
  float pitch = word & 63, volume = (word >> 9 & 7) / 7.0f, f = (float)(v->at / (speed * TICK));
  int effect = word >> 12 & 7;
  switch (effect) {
    case 1: pitch = v->pitch + (pitch - v->pitch) * f, volume = v->volume + (volume - v->volume) * f; break;
    case 2: pitch += 0.25f * (float)sin(v->phase * 0 + (v->note * speed * TICK + v->at) / RATE * 7.5 * 6.283185); break;
    case 3: pitch *= 1 - f; break;
    case 4: volume *= f; break;
    case 5: volume *= 1 - f; break;
    case 6:
    case 7: {
      int every = (effect == 6 ? 4 : 8) * TICK / (speed <= 8 ? 2 : 1);
      int i = (v->note & ~3) + ((int)((v->note * speed * TICK + v->at) / every) & 3);
      pitch = note_of(v->sfx, i & 31) & 63;
      break;
    }
  }
  *pitch_out = pitch, *volume_out = volume;
  if (++v->at >= speed * TICK) {
    v->at = 0;
    v->pitch = word & 63;
    v->volume = (word >> 9 & 7) / 7.0f;
    v->note++;
    if (v->loop >= 0 && v->note >= sound(v->sfx)[67]) v->note = v->loop;
    else if (v->note >= v->end) v->sfx = -1;
  }
  return word;
}

static double frequency_step(float pitch) { return 65.406 * pow(2, pitch / 12.0) / RATE; }

static float sample(Channel *ch) {
  Voice *v = &ch->main;
  float out = 0;
  int filters = 0;
  if (v->sfx >= 0) {
    filters = sound(v->sfx)[64];
    int buzz = filters >> 2 & 1, noiz = filters >> 1 & 1, detune = filters / 8 % 3;
    float pitch, volume;
    int index = v->sfx * 64 + v->note;
    int word = voice_step(v, &pitch, &volume);
    int kind = word >> 6 & 7;
    if (!(word & 0x8000)) {
      double step = frequency_step(pitch);
      v->phase += step;
      out = wave(kind, v->phase, v, step, buzz, noiz) * volume;
      if (detune) {
        v->detuned += step * (detune == 1 ? 1.007 : 2.004);
        out = (out + wave(kind, v->detuned, v, step, buzz, noiz) * volume) * 0.6f;
      }
    } else if (sound(kind)[66] & 0x80) {
      /* An instrument that is one cycle of samples. */
      v->phase += frequency_step(pitch);
      out = (int8_t)sound(kind)[(int)((v->phase - floor(v->phase)) * 64) & 63] / 128.0f * volume;
    } else {
      /* An instrument that is another effect, moved to this pitch. */
      Voice *in = &ch->instrument;
      if (index != ch->sounding) {
        int again = ch->sounding < 0 || in->sfx != kind || (word >> 12 & 7) == 3 ||
                    (note_of(ch->sounding >> 6, ch->sounding & 31) & 63) != (word & 63);
        if (again) voice_start(in, kind, 0, 32, in->random + 1);
        ch->sounding = index;
      }
      if (in->sfx >= 0) {
        int inner = sound(in->sfx)[64];
        float p, vol;
        int w = voice_step(in, &p, &vol);
        double step = frequency_step(p + pitch - 24);
        in->phase += step;
        out = wave(w >> 6 & 7, in->phase, in, step, inner >> 2 & 1, inner >> 1 & 1) * vol * volume;
      }
    }
  }
  /* The filters of the effect, and those that the cart pokes in memory. */
  int c = (int)(ch - channels);
  int reverb = filters / 24 % 3, dampen = filters / 72 % 3;
  if (ram[0x5f41] >> c & 1) reverb = 2;
  if (ram[0x5f43] >> c & 1) dampen = 2;
  if (ram[0x5f42] >> c & 1) out = (float)floor(out * 4 + 0.5) / 4;
  if (dampen) out = ch->low += (out - ch->low) * (dampen == 1 ? 0.5f : 0.2f);
  int delay = reverb == 2 ? 732 : 366;
  float heard = reverb ? out + ch->echo[(ch->echo_at + ECHO - delay) % ECHO] * 0.5f : out;
  ch->echo[ch->echo_at] = heard;
  ch->echo_at = (ch->echo_at + 1) % ECHO;
  return heard;
}

/* A pattern is over when its first channel that does not loop is. */
static void advance_music(void) {
  static double played;
  static int last = -1;
  if (pattern < 0) {
    last = -1;
    return;
  }
  if (pattern != last) played = 0, last = pattern;
  played++;
  int length = 0, looped = 0;
  for (int c = 0; c < 4; c++) {
    int b = ram[0x3100 + pattern * 4 + c];
    if (b & 0x40) continue;
    const uint8_t *s = sound(b & 63);
    int speed = s[65] ? s[65] : 1, from = s[66] & 127;
    if (s[67] > from) {
      if (!looped) looped = 32 * speed;
    } else if (!length) {
      length = (from ? from : 32) * speed;
    }
  }
  if (!length) length = looped;
  if (played >= (double)length * TICK) {
    last = -1;
    next_pattern();
  }
}

void p8_mix(int16_t *out, int samples) {
  for (int i = 0; i < samples; i++) {
    float v = 0;
    for (int c = 0; c < 4; c++) v += sample(&channels[c]) * (channels[c].music ? fade : 1);
    advance_music();
    if (fade_step) {
      fade += fade_step;
      if (fade >= 1) fade = 1, fade_step = 0;
      if (fade <= 0) fade = 1, fade_step = 0, play_pattern(-1);
    }
    v *= p8_muted ? 0 : 0.3f;
    out[i] = (int16_t)((v > 1 ? 1 : v < -1 ? -1 : v) * 32000);
  }
}

void p8_sfx(int n, int channel, int offset, int length) {
  plat_audio_lock(1);
  if (n == -1 || n == -2) {
    for (int c = 0; c < 4; c++)
      if (channel < 0 || c == channel) {
        if (n == -1) channels[c].main.sfx = -1;
        else channels[c].main.loop = -1;
      }
  } else if (n >= 0 && n < 64) {
    int c = channel;
    if (c < 0 || c > 3) {
      for (int i = 3; i >= 0; i--)
        if (channels[i].main.sfx < 0 && !(music_mask >> i & 1)) c = i;
      if (c < 0 || c > 3) c = 3;
    }
    start(c, n, offset & 31, length, 0);
  }
  plat_audio_lock(0);
}

void p8_music(int n, int milliseconds, int mask) {
  plat_audio_lock(1);
  music_mask = mask;
  float step = milliseconds > 0 ? 1000.0f / (milliseconds * (float)RATE) : 0;
  if (n < 0 && step && pattern >= 0) {
    fade_step = -step;
  } else {
    fade = step ? 0 : 1, fade_step = step;
    play_pattern(n >= 0 && n < 64 ? n : -1);
  }
  plat_audio_lock(0);
}

void p8_silence(void) {
  p8_music(-1, 0, 0);
  p8_sfx(-1, -1, 0, 0);
}

int p8_sound_stat(int what) {
  if (what >= 46) what -= 30;
  if (what >= 16 && what <= 19) return channels[what - 16].main.sfx;
  if (what >= 20 && what <= 23) return channels[what - 20].main.sfx < 0 ? -1 : channels[what - 20].main.note;
  return what == 24 ? pattern : 0;
}

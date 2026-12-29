// Mixes the voices of DirectSound, straight from the program's memory. A voice
// is eleven words; see `dsound.rs`.
const WORDS = 11;
const PLAYING = 0, DATA = 1, LENGTH = 2, RATE = 3, CHANNELS = 4, BITS = 5, LOOPING = 6, LEFT = 7, RIGHT = 8, POSITION = 9, SEEK = 10;

class Voices extends AudioWorkletProcessor {
  constructor() {
    super();
    this.voices = null;
    this.port.onmessage = ({ data: { memory, at, count } }) => {
      this.memory = memory;
      this.voices = new Uint32Array(memory, at, count * WORDS);
      this.gains = new Float32Array(memory, at, count * WORDS);
      // Where each voice is, in frames and parts of one.
      this.at = new Float64Array(count).fill(-1);
      this.seeks = new Uint32Array(count);
    };
  }

  process(inputs, outputs) {
    const [left, right] = outputs[0];
    const v = this.voices;
    if (!v) return true;
    for (let n = 0; n < this.at.length; n++) {
      const o = n * WORDS;
      if (!v[o + PLAYING]) {
        this.at[n] = -1;
        continue;
      }
      const channels = v[o + CHANNELS], wide = v[o + BITS] === 16, frame = channels * (wide ? 2 : 1);
      const frames = Math.floor(v[o + LENGTH] / frame);
      if (!frames) continue;
      if (this.at[n] < 0 || this.seeks[n] !== v[o + SEEK]) {
        this.seeks[n] = v[o + SEEK];
        this.at[n] = Math.floor(v[o + POSITION] / frame);
      }
      const samples = wide ? new Int16Array(this.memory, v[o + DATA], frames * channels) : new Uint8Array(this.memory, v[o + DATA], frames * channels);
      const read = wide ? (i) => samples[i] / 32768 : (i) => (samples[i] - 128) / 128;
      const step = v[o + RATE] / sampleRate;
      const gl = this.gains[o + LEFT], gr = this.gains[o + RIGHT];
      let at = this.at[n];
      for (let i = 0; i < left.length; i++) {
        if (at >= frames) {
          if (!v[o + LOOPING]) {
            v[o + PLAYING] = 0;
            at = 0;
            break;
          }
          at %= frames;
        }
        const a = Math.floor(at), b = a + 1 < frames ? a + 1 : 0, part = at - a;
        const l = read(a * channels) * (1 - part) + read(b * channels) * part;
        const r = channels > 1 ? read(a * channels + 1) * (1 - part) + read(b * channels + 1) * part : l;
        left[i] += l * gl;
        right[i] += r * gr;
        at += step;
      }
      this.at[n] = at;
      v[o + POSITION] = Math.floor(at % frames) * frame;
    }
    return true;
  }
}
registerProcessor("voices", Voices);

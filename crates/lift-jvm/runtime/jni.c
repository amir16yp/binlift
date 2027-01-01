/* The Java Native Interface, as much of it as native methods commonly use.
 * Included by jrt.c. Objects never move, so a reference is the object itself;
 * what native code makes is held until its method returns. */
#include <jni.h>
#ifdef __wasm__
/* web.c's, which stands where a C library would. */
void *memcpy(void *, const void *, size_t);
size_t strlen(const char *);
int memcmp(const void *, const void *, size_t);
char *strchr(const char *, int);
void *realloc(void *, size_t);
#endif
#ifndef __wasm__
#include <dlfcn.h>
#include <mach-o/dyld.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#endif

Obj *jrt_java_box(int32_t type, int64_t bits);
int64_t jrt_java_bits(Obj *boxed);

static JNIEnv env;
static JavaVM vm;

/* What each thread's native methods hold, and what is held for ever. */
static struct Held { Obj **at; int n, room; } locals[THREADS], globals;
static int hold(struct Held *h, Obj *o) {
    if (h->n == h->room) h->at = realloc(h->at, (size_t)(h->room = h->room ? h->room * 2 : 16) * sizeof *h->at);
    h->at[h->n] = o;
    return h->n++;
}
static jobject local(Obj *o) {
    if (o) hold(&locals[current], o);
    return (jobject)o;
}
static void jni_mark(void) {
    for (int i = 0; i < globals.n; i++) mark(globals.at[i]);
    for (int t = 0; t < THREADS; t++)
        for (int i = 0; i < locals[t].n; i++) mark(locals[t].at[i]);
}

static void jni_start(void);
JNIEnv *jrt_jni_env(void) {
    if (!env) jni_start();
    return &env;
}
void jrt_jni_hold(Obj *o) { local(o); }
static const char *program_folder(void) {
#ifdef __wasm__
    return 0;
#else
    static char path[4096];
    uint32_t size = sizeof path;
    if (_NSGetExecutablePath(path, &size)) return 0;
    char *slash = strrchr(path, '/');
    if (slash) *slash = 0;
    return path;
#endif
}
int32_t jrt_jni_enter(void) { return locals[current].n; }
void jrt_jni_leave(int32_t mark_) { locals[current].n = mark_; }

/* ---- finding the functions ---- */

static struct { Class *cls; char *name, *desc; void *code; } *registered;
static int nregistered;
static void *libraries[64];
static int nlibraries;

static int same(const char *a, const char *b) { return !strcmp(a, b); }

void *jrt_jni_find(Class *cls, const char *name, const char *desc, const char *brief, const char *full, void *linked_brief, void *linked_full) {
    for (int i = 0; i < nregistered; i++)
        if (registered[i].cls == cls && same(registered[i].name, name) && same(registered[i].desc, desc)) return registered[i].code;
    if (linked_brief) return linked_brief;
    if (linked_full) return linked_full;
#ifndef __wasm__
    for (int i = -1; i < nlibraries; i++) {
        void *in = i < 0 ? RTLD_DEFAULT : libraries[i];
        void *f = dlsym(in, brief);
        if (!f) f = dlsym(in, full);
        if (f) return f;
    }
#endif
    jrt_throw("java.lang.UnsatisfiedLinkError", brief);
    return 0;
}

static int load(const char *path) {
#ifdef __wasm__
    return 0;
#else
    jrt_jni_env();
    void *l = dlopen(path, RTLD_NOW | RTLD_GLOBAL);
    if (!l) return 0;
    if (nlibraries < 64) libraries[nlibraries++] = l;
    jint (*onload)(JavaVM *, void *) = (jint (*)(JavaVM *, void *))dlsym(l, "JNI_OnLoad");
    if (onload) onload(&vm, 0);
    return 1;
#endif
}
/* Code that is linked in starts when the first library is asked for. */
static void started(void) {
#ifdef JRT_ONLOAD
    extern jint JNI_OnLoad(JavaVM *, void *);
    static int done;
    if (!done) {
        done = 1;
        jrt_jni_env();
        JNI_OnLoad(&vm, 0);
    }
#endif
}
/* A browser has its native code linked in, and nothing to load. */
void J_java_lang_System_load(String *path) {
    if (!path) { jrt_throw_null(); return; }
    started();
#ifndef __wasm__
    if (!load(utf8(path))) jrt_throw("java.lang.UnsatisfiedLinkError", "cannot load the library");
#endif
}
void J_java_lang_System_loadLibrary(String *name) {
    if (!name) { jrt_throw_null(); return; }
    started();
#ifndef __wasm__
    const char *n = utf8(name);
    const char *folders[] = {getenv("JAVA_LIBRARY_PATH"), program_folder(), "."};
    for (int i = 0; i < 3; i++) {
        char path[4096];
        if (!folders[i]) continue;
        snprintf(path, sizeof path, "%s/lib%s.dylib", folders[i], n);
        if (load(path)) return;
    }
#ifndef JRT_LINKED
    jrt_throw("java.lang.UnsatisfiedLinkError", "no such library beside the program, here or in JAVA_LIBRARY_PATH");
#endif
#endif
}

/* ---- members ---- */

typedef struct { Class *cls; int32_t index, flags; char *name, *desc; } Member;

static char *copy(const char *s, int n) {
    char *c = malloc((size_t)n + 1);
    memcpy(c, s, (size_t)n);
    c[n] = 0;
    return c;
}
/* A line of a class's list: kind, flags, name, descriptor. */
static Member *look(Class *c, char kind, const char *name, const char *desc, int is_static) {
    if (!c) return 0;
    const char *at = c->members;
    /* The first line is of the class itself. */
    while (at && *at && *at++ != '\n') {}
    for (int index = 0; at && *at; index++) {
        char k = *at;
        at += 2;
        int flags = 0;
        while (*at != ' ') flags = flags * 10 + *at++ - '0';
        const char *n = ++at;
        while (*at != ' ') at++;
        int nn = (int)(at - n);
        const char *d = ++at;
        while (*at != ' ') at++;
        int nd = (int)(at - d);
        while (*at != '\n') at++;
        at++;
        int wanted = kind == 'F' ? k == 'F' : kind == 'C' ? k == 'C' : k == 'M';
        if (wanted && !!(flags & 8) == is_static && nn == (int)strlen(name) && !memcmp(n, name, (size_t)nn) && nd == (int)strlen(desc) && !memcmp(d, desc, (size_t)nd)) {
            Member *m = malloc(sizeof *m);
            *m = (Member){c, index, flags, copy(n, nn), copy(d, nd)};
            return m;
        }
    }
    if (kind == 'C') return 0;
    Member *m = look(c->super, kind, name, desc, is_static);
    for (int i = 0; !m && i < c->ninterfaces; i++) m = look(c->interfaces[i], kind, name, desc, is_static);
    return m;
}

static int64_t bits_of(char type, jvalue v) {
    union { double d; float f; int64_t j; } u;
    switch (type) {
    case 'Z': return v.z != 0;
    case 'B': return v.b;
    case 'C': return v.c;
    case 'S': return v.s;
    case 'I': return v.i;
    case 'F': u.j = 0; u.f = v.f; return u.j;
    case 'D': u.d = v.d; return u.j;
    default: return v.j;
    }
}
static const char *after(const char *d) {
    while (*d == '[') d++;
    if (*d == 'L')
        while (*d != ';') d++;
    return d + 1;
}
static Obj *boxed(const char *d, jvalue v) {
    return *d == 'L' || *d == '[' ? (Obj *)v.l : jrt_java_box(*d, bits_of(*d, v));
}
/* Call through reflection. For a field, no value reads it. */
static jvalue invoke(jmethodID id, jobject self, const jvalue *args) {
    Member *m = (Member *)id;
    jvalue r;
    r.j = 0;
    if (!m) { jrt_throw_null(); return r; }
    if (jrt_exc) return r;
    int field = m->desc[0] != '(';
    int count = 0;
    if (field) count = args != 0;
    else
        for (const char *d = m->desc + 1; *d != ')'; d = after(d)) count++;
    Obj *array = jrt_new_array(find_class("[Ljava.lang.Object;"), count);
    int mine = jrt_jni_enter();
    local(array);
    local((Obj *)self);
    const char *d = field ? m->desc : m->desc + 1;
    for (int i = 0; i < count; i++, d = after(d)) {
        Obj *o = boxed(d, args[i]);
        ((Obj **)((Array *)array + 1))[i] = o;
    }
    Obj *result = m->cls->reflect(m->index, (Obj *)self, field && !args ? 0 : array);
    jrt_jni_leave(mine);
    const char *type = field ? m->desc : strchr(m->desc, ')') + 1;
    if (!field && m->name[0] == '<') type = "L"; /* a constructor gives the object */
    if (jrt_exc || *type == 'V' || (field && args)) return r;
    if (*type == 'L' || *type == '[') {
        r.l = local(result);
        return r;
    }
    int64_t bits = jrt_java_bits(result);
    union { int64_t j; float f; double d; } u = {bits};
    switch (*type) {
    case 'Z': r.z = (jboolean)bits; break;
    case 'B': r.b = (jbyte)bits; break;
    case 'C': r.c = (jchar)bits; break;
    case 'S': r.s = (jshort)bits; break;
    case 'I': r.i = (jint)bits; break;
    case 'F': r.f = u.f; break;
    case 'D': r.d = u.d; break;
    default: r.j = bits;
    }
    return r;
}
static void gather(jmethodID id, va_list v, jvalue *a) {
    Member *m = (Member *)id;
    if (!m) return;
    int i = 0;
    for (const char *d = m->desc + 1; *d != ')' && i < 32; d = after(d), i++)
        switch (*d) {
        case 'Z': a[i].z = (jboolean)va_arg(v, int); break;
        case 'B': a[i].b = (jbyte)va_arg(v, int); break;
        case 'C': a[i].c = (jchar)va_arg(v, int); break;
        case 'S': a[i].s = (jshort)va_arg(v, int); break;
        case 'I': a[i].i = va_arg(v, jint); break;
        case 'J': a[i].j = va_arg(v, jlong); break;
        case 'F': a[i].f = (jfloat)va_arg(v, double); break;
        case 'D': a[i].d = va_arg(v, double); break;
        default: a[i].l = va_arg(v, jobject);
        }
}

/* ---- the functions of JNIEnv ---- */

static jint JNICALL GetVersion(JNIEnv *e) { return JNI_VERSION_1_8; }
static jclass JNICALL FindClass(JNIEnv *e, const char *name) {
    char dotted[512];
    int i = 0;
    for (; name[i] && i < 511; i++) dotted[i] = name[i] == '/' ? '.' : name[i];
    dotted[i] = 0;
    for (int c = 0; c < jrt_class_count; c++)
        if (same(jrt_classes[c]->name, dotted)) return (jclass)jrt_mirror(jrt_classes[c]);
    jrt_throw("java.lang.NoClassDefFoundError", name);
    return 0;
}
static jclass JNICALL GetSuperclass(JNIEnv *e, jclass k) {
    Class *s = handle_of((Obj *)k)->super;
    return s ? (jclass)jrt_mirror(s) : 0;
}
static jboolean JNICALL IsAssignableFrom(JNIEnv *e, jclass from, jclass to) { return assignable(handle_of((Obj *)from), handle_of((Obj *)to)); }
static jclass JNICALL GetObjectClass(JNIEnv *e, jobject o) { return (jclass)jrt_mirror(((Obj *)o)->cls); }
static jboolean JNICALL IsInstanceOf(JNIEnv *e, jobject o, jclass k) { return !o || assignable(((Obj *)o)->cls, handle_of((Obj *)k)); }
static jboolean JNICALL IsSameObject(JNIEnv *e, jobject a, jobject b) { return a == b; }

static jint JNICALL Throw(JNIEnv *e, jthrowable t) { jrt_exc = (Obj *)t; return 0; }
static jint JNICALL ThrowNew(JNIEnv *e, jclass k, const char *message) {
    jrt_throw(handle_of((Obj *)k)->name, message);
    return 0;
}
static jthrowable JNICALL ExceptionOccurred(JNIEnv *e) { return (jthrowable)local(jrt_exc); }
static jboolean JNICALL ExceptionCheck(JNIEnv *e) { return jrt_exc != 0; }
static void JNICALL ExceptionClear(JNIEnv *e) { jrt_exc = 0; }
static void JNICALL ExceptionDescribe(JNIEnv *e) {
    if (!jrt_exc) return;
    Obj *t = jrt_exc;
    jrt_exc = 0;
    local(t);
    jrt_java_uncaught(threads[current].object, t);
    jrt_exc = t;
}
static void JNICALL FatalError(JNIEnv *e, const char *message) { host_fail(message); }

static jobject JNICALL NewGlobalRef(JNIEnv *e, jobject o) {
    if (o) hold(&globals, (Obj *)o);
    return o;
}
static void JNICALL DeleteGlobalRef(JNIEnv *e, jobject o) {
    for (int i = globals.n - 1; o && i >= 0; i--)
        if (globals.at[i] == (Obj *)o) {
            globals.at[i] = globals.at[--globals.n];
            return;
        }
}
/* Weak references are not followed: they hold nothing. */
static jweak JNICALL NewWeakGlobalRef(JNIEnv *e, jobject o) { return (jweak)NewGlobalRef(e, o); }
static void JNICALL DeleteWeakGlobalRef(JNIEnv *e, jweak o) { DeleteGlobalRef(e, (jobject)o); }
static jobject JNICALL NewLocalRef(JNIEnv *e, jobject o) { return local((Obj *)o); }
static void JNICALL DeleteLocalRef(JNIEnv *e, jobject o) {}
static jint JNICALL EnsureLocalCapacity(JNIEnv *e, jint n) { return 0; }
static jint JNICALL PushLocalFrame(JNIEnv *e, jint n) { return 0; }
static jobject JNICALL PopLocalFrame(JNIEnv *e, jobject o) { return o; }

static jmethodID JNICALL GetMethodID(JNIEnv *e, jclass k, const char *name, const char *desc) {
    Member *m = look(handle_of((Obj *)k), same(name, "<init>") ? 'C' : 'M', name, desc, 0);
    if (!m) jrt_throw("java.lang.NoSuchMethodError", name);
    return (jmethodID)m;
}
static jmethodID JNICALL GetStaticMethodID(JNIEnv *e, jclass k, const char *name, const char *desc) {
    Member *m = look(handle_of((Obj *)k), 'M', name, desc, 1);
    if (!m) jrt_throw("java.lang.NoSuchMethodError", name);
    return (jmethodID)m;
}
static jfieldID JNICALL GetFieldID(JNIEnv *e, jclass k, const char *name, const char *desc) {
    Member *m = look(handle_of((Obj *)k), 'F', name, desc, 0);
    if (!m) jrt_throw("java.lang.NoSuchFieldError", name);
    return (jfieldID)m;
}
static jfieldID JNICALL GetStaticFieldID(JNIEnv *e, jclass k, const char *name, const char *desc) {
    Member *m = look(handle_of((Obj *)k), 'F', name, desc, 1);
    if (!m) jrt_throw("java.lang.NoSuchFieldError", name);
    return (jfieldID)m;
}
static jobject JNICALL NewObjectA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { return invoke(m, 0, a).l; }
static jobject JNICALL NewObjectV(JNIEnv *e, jclass k, jmethodID m, va_list v) {
    jvalue a[32];
    gather(m, v, a);
    return invoke(m, 0, a).l;
}
static jobject JNICALL NewObject(JNIEnv *e, jclass k, jmethodID m, ...) {
    va_list v;
    va_start(v, m);
    jvalue a[32];
    gather(m, v, a);
    va_end(v);
    return invoke(m, 0, a).l;
}
static jobject JNICALL CallObjectMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return (jobject)r.l; }
static jobject JNICALL CallObjectMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return (jobject)r.l; }
static jobject JNICALL CallObjectMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return (jobject)r.l; }
static jobject JNICALL CallStaticObjectMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return (jobject)r.l; }
static jobject JNICALL CallStaticObjectMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return (jobject)r.l; }
static jobject JNICALL CallStaticObjectMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return (jobject)r.l; }
static jboolean JNICALL CallBooleanMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return r.z; }
static jboolean JNICALL CallBooleanMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return r.z; }
static jboolean JNICALL CallBooleanMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return r.z; }
static jboolean JNICALL CallStaticBooleanMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return r.z; }
static jboolean JNICALL CallStaticBooleanMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return r.z; }
static jboolean JNICALL CallStaticBooleanMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return r.z; }
static jbyte JNICALL CallByteMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return r.b; }
static jbyte JNICALL CallByteMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return r.b; }
static jbyte JNICALL CallByteMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return r.b; }
static jbyte JNICALL CallStaticByteMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return r.b; }
static jbyte JNICALL CallStaticByteMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return r.b; }
static jbyte JNICALL CallStaticByteMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return r.b; }
static jchar JNICALL CallCharMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return r.c; }
static jchar JNICALL CallCharMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return r.c; }
static jchar JNICALL CallCharMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return r.c; }
static jchar JNICALL CallStaticCharMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return r.c; }
static jchar JNICALL CallStaticCharMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return r.c; }
static jchar JNICALL CallStaticCharMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return r.c; }
static jshort JNICALL CallShortMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return r.s; }
static jshort JNICALL CallShortMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return r.s; }
static jshort JNICALL CallShortMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return r.s; }
static jshort JNICALL CallStaticShortMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return r.s; }
static jshort JNICALL CallStaticShortMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return r.s; }
static jshort JNICALL CallStaticShortMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return r.s; }
static jint JNICALL CallIntMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return r.i; }
static jint JNICALL CallIntMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return r.i; }
static jint JNICALL CallIntMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return r.i; }
static jint JNICALL CallStaticIntMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return r.i; }
static jint JNICALL CallStaticIntMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return r.i; }
static jint JNICALL CallStaticIntMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return r.i; }
static jlong JNICALL CallLongMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return r.j; }
static jlong JNICALL CallLongMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return r.j; }
static jlong JNICALL CallLongMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return r.j; }
static jlong JNICALL CallStaticLongMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return r.j; }
static jlong JNICALL CallStaticLongMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return r.j; }
static jlong JNICALL CallStaticLongMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return r.j; }
static jfloat JNICALL CallFloatMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return r.f; }
static jfloat JNICALL CallFloatMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return r.f; }
static jfloat JNICALL CallFloatMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return r.f; }
static jfloat JNICALL CallStaticFloatMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return r.f; }
static jfloat JNICALL CallStaticFloatMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return r.f; }
static jfloat JNICALL CallStaticFloatMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return r.f; }
static jdouble JNICALL CallDoubleMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r; return r.d; }
static jdouble JNICALL CallDoubleMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r; return r.d; }
static jdouble JNICALL CallDoubleMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r; return r.d; }
static jdouble JNICALL CallStaticDoubleMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r; return r.d; }
static jdouble JNICALL CallStaticDoubleMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r; return r.d; }
static jdouble JNICALL CallStaticDoubleMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r; return r.d; }
static void JNICALL CallVoidMethodA(JNIEnv *e, jobject o, jmethodID m, const jvalue *a) { jvalue r = invoke(m, o, a); (void)r;  }
static void JNICALL CallVoidMethodV(JNIEnv *e, jobject o, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, o, a); (void)r;  }
static void JNICALL CallVoidMethod(JNIEnv *e, jobject o, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, o, a); (void)r;  }
static void JNICALL CallStaticVoidMethodA(JNIEnv *e, jclass k, jmethodID m, const jvalue *a) { jvalue r = invoke(m, 0, a); (void)r;  }
static void JNICALL CallStaticVoidMethodV(JNIEnv *e, jclass k, jmethodID m, va_list v) { jvalue a[32]; gather(m, v, a); jvalue r = invoke(m, 0, a); (void)r;  }
static void JNICALL CallStaticVoidMethod(JNIEnv *e, jclass k, jmethodID m, ...) { va_list v; va_start(v, m); jvalue a[32]; gather(m, v, a); va_end(v); jvalue r = invoke(m, 0, a); (void)r;  }
static jobject JNICALL GetObjectField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return (jobject)r.l; }
static void JNICALL SetObjectField(JNIEnv *e, jobject o, jfieldID f, jobject x) { jvalue v; v.l = x; invoke((jmethodID)f, o, &v); }
static jobject JNICALL GetStaticObjectField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return (jobject)r.l; }
static void JNICALL SetStaticObjectField(JNIEnv *e, jclass k, jfieldID f, jobject x) { jvalue v; v.l = x; invoke((jmethodID)f, 0, &v); }
static jboolean JNICALL GetBooleanField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return r.z; }
static void JNICALL SetBooleanField(JNIEnv *e, jobject o, jfieldID f, jboolean x) { jvalue v; v.z = x; invoke((jmethodID)f, o, &v); }
static jboolean JNICALL GetStaticBooleanField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return r.z; }
static void JNICALL SetStaticBooleanField(JNIEnv *e, jclass k, jfieldID f, jboolean x) { jvalue v; v.z = x; invoke((jmethodID)f, 0, &v); }
static jbyte JNICALL GetByteField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return r.b; }
static void JNICALL SetByteField(JNIEnv *e, jobject o, jfieldID f, jbyte x) { jvalue v; v.b = x; invoke((jmethodID)f, o, &v); }
static jbyte JNICALL GetStaticByteField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return r.b; }
static void JNICALL SetStaticByteField(JNIEnv *e, jclass k, jfieldID f, jbyte x) { jvalue v; v.b = x; invoke((jmethodID)f, 0, &v); }
static jchar JNICALL GetCharField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return r.c; }
static void JNICALL SetCharField(JNIEnv *e, jobject o, jfieldID f, jchar x) { jvalue v; v.c = x; invoke((jmethodID)f, o, &v); }
static jchar JNICALL GetStaticCharField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return r.c; }
static void JNICALL SetStaticCharField(JNIEnv *e, jclass k, jfieldID f, jchar x) { jvalue v; v.c = x; invoke((jmethodID)f, 0, &v); }
static jshort JNICALL GetShortField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return r.s; }
static void JNICALL SetShortField(JNIEnv *e, jobject o, jfieldID f, jshort x) { jvalue v; v.s = x; invoke((jmethodID)f, o, &v); }
static jshort JNICALL GetStaticShortField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return r.s; }
static void JNICALL SetStaticShortField(JNIEnv *e, jclass k, jfieldID f, jshort x) { jvalue v; v.s = x; invoke((jmethodID)f, 0, &v); }
static jint JNICALL GetIntField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return r.i; }
static void JNICALL SetIntField(JNIEnv *e, jobject o, jfieldID f, jint x) { jvalue v; v.i = x; invoke((jmethodID)f, o, &v); }
static jint JNICALL GetStaticIntField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return r.i; }
static void JNICALL SetStaticIntField(JNIEnv *e, jclass k, jfieldID f, jint x) { jvalue v; v.i = x; invoke((jmethodID)f, 0, &v); }
static jlong JNICALL GetLongField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return r.j; }
static void JNICALL SetLongField(JNIEnv *e, jobject o, jfieldID f, jlong x) { jvalue v; v.j = x; invoke((jmethodID)f, o, &v); }
static jlong JNICALL GetStaticLongField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return r.j; }
static void JNICALL SetStaticLongField(JNIEnv *e, jclass k, jfieldID f, jlong x) { jvalue v; v.j = x; invoke((jmethodID)f, 0, &v); }
static jfloat JNICALL GetFloatField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return r.f; }
static void JNICALL SetFloatField(JNIEnv *e, jobject o, jfieldID f, jfloat x) { jvalue v; v.f = x; invoke((jmethodID)f, o, &v); }
static jfloat JNICALL GetStaticFloatField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return r.f; }
static void JNICALL SetStaticFloatField(JNIEnv *e, jclass k, jfieldID f, jfloat x) { jvalue v; v.f = x; invoke((jmethodID)f, 0, &v); }
static jdouble JNICALL GetDoubleField(JNIEnv *e, jobject o, jfieldID f) { jvalue r = invoke((jmethodID)f, o, 0); return r.d; }
static void JNICALL SetDoubleField(JNIEnv *e, jobject o, jfieldID f, jdouble x) { jvalue v; v.d = x; invoke((jmethodID)f, o, &v); }
static jdouble JNICALL GetStaticDoubleField(JNIEnv *e, jclass k, jfieldID f) { jvalue r = invoke((jmethodID)f, 0, 0); return r.d; }
static void JNICALL SetStaticDoubleField(JNIEnv *e, jclass k, jfieldID f, jdouble x) { jvalue v; v.d = x; invoke((jmethodID)f, 0, &v); }
static jbooleanArray JNICALL NewBooleanArray(JNIEnv *e, jsize n) { return (jbooleanArray)local(jrt_new_array(find_class("[Z"), n)); }
static jboolean *JNICALL GetBooleanArrayElements(JNIEnv *e, jbooleanArray a, jboolean *copy) { if (copy) *copy = 0; return (jboolean *)((Array *)a + 1); }
static void JNICALL ReleaseBooleanArrayElements(JNIEnv *e, jbooleanArray a, jboolean *p, jint mode) {}
static void JNICALL GetBooleanArrayRegion(JNIEnv *e, jbooleanArray a, jsize from, jsize n, jboolean *into) { if (within((Obj *)a, from, n)) memcpy(into, (jboolean *)((Array *)a + 1) + from, (size_t)n * 1); }
static void JNICALL SetBooleanArrayRegion(JNIEnv *e, jbooleanArray a, jsize from, jsize n, const jboolean *p) { if (within((Obj *)a, from, n)) memcpy((jboolean *)((Array *)a + 1) + from, p, (size_t)n * 1); }
static jbyteArray JNICALL NewByteArray(JNIEnv *e, jsize n) { return (jbyteArray)local(jrt_new_array(find_class("[B"), n)); }
static jbyte *JNICALL GetByteArrayElements(JNIEnv *e, jbyteArray a, jboolean *copy) { if (copy) *copy = 0; return (jbyte *)((Array *)a + 1); }
static void JNICALL ReleaseByteArrayElements(JNIEnv *e, jbyteArray a, jbyte *p, jint mode) {}
static void JNICALL GetByteArrayRegion(JNIEnv *e, jbyteArray a, jsize from, jsize n, jbyte *into) { if (within((Obj *)a, from, n)) memcpy(into, (jbyte *)((Array *)a + 1) + from, (size_t)n * 1); }
static void JNICALL SetByteArrayRegion(JNIEnv *e, jbyteArray a, jsize from, jsize n, const jbyte *p) { if (within((Obj *)a, from, n)) memcpy((jbyte *)((Array *)a + 1) + from, p, (size_t)n * 1); }
static jcharArray JNICALL NewCharArray(JNIEnv *e, jsize n) { return (jcharArray)local(jrt_new_array(find_class("[C"), n)); }
static jchar *JNICALL GetCharArrayElements(JNIEnv *e, jcharArray a, jboolean *copy) { if (copy) *copy = 0; return (jchar *)((Array *)a + 1); }
static void JNICALL ReleaseCharArrayElements(JNIEnv *e, jcharArray a, jchar *p, jint mode) {}
static void JNICALL GetCharArrayRegion(JNIEnv *e, jcharArray a, jsize from, jsize n, jchar *into) { if (within((Obj *)a, from, n)) memcpy(into, (jchar *)((Array *)a + 1) + from, (size_t)n * 2); }
static void JNICALL SetCharArrayRegion(JNIEnv *e, jcharArray a, jsize from, jsize n, const jchar *p) { if (within((Obj *)a, from, n)) memcpy((jchar *)((Array *)a + 1) + from, p, (size_t)n * 2); }
static jshortArray JNICALL NewShortArray(JNIEnv *e, jsize n) { return (jshortArray)local(jrt_new_array(find_class("[S"), n)); }
static jshort *JNICALL GetShortArrayElements(JNIEnv *e, jshortArray a, jboolean *copy) { if (copy) *copy = 0; return (jshort *)((Array *)a + 1); }
static void JNICALL ReleaseShortArrayElements(JNIEnv *e, jshortArray a, jshort *p, jint mode) {}
static void JNICALL GetShortArrayRegion(JNIEnv *e, jshortArray a, jsize from, jsize n, jshort *into) { if (within((Obj *)a, from, n)) memcpy(into, (jshort *)((Array *)a + 1) + from, (size_t)n * 2); }
static void JNICALL SetShortArrayRegion(JNIEnv *e, jshortArray a, jsize from, jsize n, const jshort *p) { if (within((Obj *)a, from, n)) memcpy((jshort *)((Array *)a + 1) + from, p, (size_t)n * 2); }
static jintArray JNICALL NewIntArray(JNIEnv *e, jsize n) { return (jintArray)local(jrt_new_array(find_class("[I"), n)); }
static jint *JNICALL GetIntArrayElements(JNIEnv *e, jintArray a, jboolean *copy) { if (copy) *copy = 0; return (jint *)((Array *)a + 1); }
static void JNICALL ReleaseIntArrayElements(JNIEnv *e, jintArray a, jint *p, jint mode) {}
static void JNICALL GetIntArrayRegion(JNIEnv *e, jintArray a, jsize from, jsize n, jint *into) { if (within((Obj *)a, from, n)) memcpy(into, (jint *)((Array *)a + 1) + from, (size_t)n * 4); }
static void JNICALL SetIntArrayRegion(JNIEnv *e, jintArray a, jsize from, jsize n, const jint *p) { if (within((Obj *)a, from, n)) memcpy((jint *)((Array *)a + 1) + from, p, (size_t)n * 4); }
static jlongArray JNICALL NewLongArray(JNIEnv *e, jsize n) { return (jlongArray)local(jrt_new_array(find_class("[J"), n)); }
static jlong *JNICALL GetLongArrayElements(JNIEnv *e, jlongArray a, jboolean *copy) { if (copy) *copy = 0; return (jlong *)((Array *)a + 1); }
static void JNICALL ReleaseLongArrayElements(JNIEnv *e, jlongArray a, jlong *p, jint mode) {}
static void JNICALL GetLongArrayRegion(JNIEnv *e, jlongArray a, jsize from, jsize n, jlong *into) { if (within((Obj *)a, from, n)) memcpy(into, (jlong *)((Array *)a + 1) + from, (size_t)n * 8); }
static void JNICALL SetLongArrayRegion(JNIEnv *e, jlongArray a, jsize from, jsize n, const jlong *p) { if (within((Obj *)a, from, n)) memcpy((jlong *)((Array *)a + 1) + from, p, (size_t)n * 8); }
static jfloatArray JNICALL NewFloatArray(JNIEnv *e, jsize n) { return (jfloatArray)local(jrt_new_array(find_class("[F"), n)); }
static jfloat *JNICALL GetFloatArrayElements(JNIEnv *e, jfloatArray a, jboolean *copy) { if (copy) *copy = 0; return (jfloat *)((Array *)a + 1); }
static void JNICALL ReleaseFloatArrayElements(JNIEnv *e, jfloatArray a, jfloat *p, jint mode) {}
static void JNICALL GetFloatArrayRegion(JNIEnv *e, jfloatArray a, jsize from, jsize n, jfloat *into) { if (within((Obj *)a, from, n)) memcpy(into, (jfloat *)((Array *)a + 1) + from, (size_t)n * 4); }
static void JNICALL SetFloatArrayRegion(JNIEnv *e, jfloatArray a, jsize from, jsize n, const jfloat *p) { if (within((Obj *)a, from, n)) memcpy((jfloat *)((Array *)a + 1) + from, p, (size_t)n * 4); }
static jdoubleArray JNICALL NewDoubleArray(JNIEnv *e, jsize n) { return (jdoubleArray)local(jrt_new_array(find_class("[D"), n)); }
static jdouble *JNICALL GetDoubleArrayElements(JNIEnv *e, jdoubleArray a, jboolean *copy) { if (copy) *copy = 0; return (jdouble *)((Array *)a + 1); }
static void JNICALL ReleaseDoubleArrayElements(JNIEnv *e, jdoubleArray a, jdouble *p, jint mode) {}
static void JNICALL GetDoubleArrayRegion(JNIEnv *e, jdoubleArray a, jsize from, jsize n, jdouble *into) { if (within((Obj *)a, from, n)) memcpy(into, (jdouble *)((Array *)a + 1) + from, (size_t)n * 8); }
static void JNICALL SetDoubleArrayRegion(JNIEnv *e, jdoubleArray a, jsize from, jsize n, const jdouble *p) { if (within((Obj *)a, from, n)) memcpy((jdouble *)((Array *)a + 1) + from, p, (size_t)n * 8); }

/* ---- strings ---- */

static jstring JNICALL NewString(JNIEnv *e, const jchar *text, jsize n) { return (jstring)local((Obj *)new_string(text, n)); }
static jsize JNICALL GetStringLength(JNIEnv *e, jstring s) { return ((String *)s)->value->length; }
static const jchar *JNICALL GetStringChars(JNIEnv *e, jstring s, jboolean *is_copy) {
    if (is_copy) *is_copy = 0;
    return chars((String *)s);
}
static void JNICALL ReleaseStringChars(JNIEnv *e, jstring s, const jchar *c) {}
static jstring JNICALL NewStringUTF(JNIEnv *e, const char *text) {
    if (!text) return 0;
    int n = (int)strlen(text), w = 0;
    uint16_t *wide = malloc((size_t)(n + 1) * 2);
    for (int i = 0; i < n;) {
        uint32_t c = (unsigned char)text[i++];
        if (c >= 0x80) {
            int more = c >= 0xf0 ? 3 : c >= 0xe0 ? 2 : 1;
            c &= 0x3f >> more;
            while (more-- && i < n) c = c << 6 | (text[i++] & 63);
        }
        if (c >= 0x10000) wide[w++] = (uint16_t)(0xd800 | ((c - 0x10000) >> 10)), c = 0xdc00 | (c & 1023);
        wide[w++] = (uint16_t)c;
    }
    jobject s = local((Obj *)new_string(wide, w));
    free(wide);
    return (jstring)s;
}
static int encode(const uint16_t *c, int n, char *out) {
    int at = 0;
    for (int i = 0; i < n; i++) {
        uint32_t v = c[i];
        if (v >= 0xd800 && v < 0xdc00 && i + 1 < n) v = 0x10000 + ((v - 0xd800) << 10) + (c[++i] - 0xdc00);
        if (v < 0x80) out[at++] = (char)v;
        else if (v < 0x800) out[at++] = (char)(0xc0 | v >> 6), out[at++] = (char)(0x80 | (v & 63));
        else if (v < 0x10000) out[at++] = (char)(0xe0 | v >> 12), out[at++] = (char)(0x80 | ((v >> 6) & 63)), out[at++] = (char)(0x80 | (v & 63));
        else out[at++] = (char)(0xf0 | v >> 18), out[at++] = (char)(0x80 | ((v >> 12) & 63)), out[at++] = (char)(0x80 | ((v >> 6) & 63)), out[at++] = (char)(0x80 | (v & 63));
    }
    out[at] = 0;
    return at;
}
static const char *JNICALL GetStringUTFChars(JNIEnv *e, jstring s, jboolean *is_copy) {
    if (is_copy) *is_copy = 1;
    int n = ((String *)s)->value->length;
    char *out = malloc((size_t)n * 3 + 1);
    encode(chars((String *)s), n, out);
    return out;
}
static void JNICALL ReleaseStringUTFChars(JNIEnv *e, jstring s, const char *c) { free((void *)c); }
static jsize JNICALL GetStringUTFLength(JNIEnv *e, jstring s) {
    const char *c = GetStringUTFChars(e, s, 0);
    jsize n = (jsize)strlen(c);
    free((void *)c);
    return n;
}
static void JNICALL GetStringRegion(JNIEnv *e, jstring s, jsize from, jsize n, jchar *into) {
    if (within((Obj *)((String *)s)->value, from, n)) memcpy(into, chars((String *)s) + from, (size_t)n * 2);
}
static void JNICALL GetStringUTFRegion(JNIEnv *e, jstring s, jsize from, jsize n, char *into) {
    if (within((Obj *)((String *)s)->value, from, n)) encode(chars((String *)s) + from, n, into);
}

/* ---- arrays of objects, and the rest ---- */

static jsize JNICALL GetArrayLength(JNIEnv *e, jarray a) { return ((Array *)a)->length; }
static jobjectArray JNICALL NewObjectArray(JNIEnv *e, jsize n, jclass of, jobject initial) {
    const char *name = handle_of((Obj *)of)->name;
    char array[520];
    int at = 0;
    array[at++] = '[';
    if (*name != '[') array[at++] = 'L';
    while (*name && at < 516) array[at++] = *name++;
    if (array[1] == 'L') array[at++] = ';';
    array[at] = 0;
    Class *c = 0;
    for (int i = 0; i < jrt_class_count; i++)
        if (same(jrt_classes[i]->name, array)) c = jrt_classes[i];
    Obj *a = jrt_new_array(c ? c : find_class("[Ljava.lang.Object;"), n);
    for (int i = 0; i < n; i++) ((Obj **)((Array *)a + 1))[i] = (Obj *)initial;
    return (jobjectArray)local(a);
}
static jobject JNICALL GetObjectArrayElement(JNIEnv *e, jobjectArray a, jsize i) {
    return within((Obj *)a, i, 1) ? local(((Obj **)((Array *)a + 1))[i]) : 0;
}
static void JNICALL SetObjectArrayElement(JNIEnv *e, jobjectArray a, jsize i, jobject o) {
    if (within((Obj *)a, i, 1)) ((Obj **)((Array *)a + 1))[i] = (Obj *)o;
}
static void *JNICALL GetPrimitiveArrayCritical(JNIEnv *e, jarray a, jboolean *is_copy) {
    if (is_copy) *is_copy = 0;
    return (Array *)a + 1;
}
static void JNICALL ReleasePrimitiveArrayCritical(JNIEnv *e, jarray a, void *p, jint mode) {}
static jint JNICALL MonitorEnter(JNIEnv *e, jobject o) { jrt_lock((Obj *)o); return 0; }
static jint JNICALL MonitorExit(JNIEnv *e, jobject o) { jrt_unlock((Obj *)o); return 0; }
static jint JNICALL RegisterNatives(JNIEnv *e, jclass k, const JNINativeMethod *methods, jint n) {
    registered = realloc(registered, (size_t)(nregistered + n) * sizeof *registered);
    for (int i = 0; i < n; i++) {
        registered[nregistered].cls = handle_of((Obj *)k);
        registered[nregistered].name = copy(methods[i].name, (int)strlen(methods[i].name));
        registered[nregistered].desc = copy(methods[i].signature, (int)strlen(methods[i].signature));
        registered[nregistered++].code = methods[i].fnPtr;
    }
    return 0;
}
static jint JNICALL UnregisterNatives(JNIEnv *e, jclass k) { return 0; }
static jint JNICALL GetJavaVM(JNIEnv *e, JavaVM **out) { *out = &vm; return 0; }
static jint JNICALL AttachCurrentThread(JavaVM *v, void **out, void *args) { *out = &env; return 0; }
static jint JNICALL DetachCurrentThread(JavaVM *v) { return 0; }
static jint JNICALL GetEnv(JavaVM *v, void **out, jint version) { *out = &env; return 0; }
static jint JNICALL DestroyJavaVM(JavaVM *v) { return 0; }
static void missing(void) { host_fail("native code called a JNI function that is not provided"); }

static struct JNINativeInterface_ functions;
static struct JNIInvokeInterface_ invocation;
static void jni_start(void) {
    void **slot = (void **)&functions;
    for (size_t i = 4; i < sizeof functions / sizeof *slot; i++) slot[i] = (void *)missing;
    functions.CallObjectMethod = CallObjectMethod;
    functions.CallObjectMethodV = CallObjectMethodV;
    functions.CallObjectMethodA = CallObjectMethodA;
    functions.CallStaticObjectMethod = CallStaticObjectMethod;
    functions.CallStaticObjectMethodV = CallStaticObjectMethodV;
    functions.CallStaticObjectMethodA = CallStaticObjectMethodA;
    functions.CallBooleanMethod = CallBooleanMethod;
    functions.CallBooleanMethodV = CallBooleanMethodV;
    functions.CallBooleanMethodA = CallBooleanMethodA;
    functions.CallStaticBooleanMethod = CallStaticBooleanMethod;
    functions.CallStaticBooleanMethodV = CallStaticBooleanMethodV;
    functions.CallStaticBooleanMethodA = CallStaticBooleanMethodA;
    functions.CallByteMethod = CallByteMethod;
    functions.CallByteMethodV = CallByteMethodV;
    functions.CallByteMethodA = CallByteMethodA;
    functions.CallStaticByteMethod = CallStaticByteMethod;
    functions.CallStaticByteMethodV = CallStaticByteMethodV;
    functions.CallStaticByteMethodA = CallStaticByteMethodA;
    functions.CallCharMethod = CallCharMethod;
    functions.CallCharMethodV = CallCharMethodV;
    functions.CallCharMethodA = CallCharMethodA;
    functions.CallStaticCharMethod = CallStaticCharMethod;
    functions.CallStaticCharMethodV = CallStaticCharMethodV;
    functions.CallStaticCharMethodA = CallStaticCharMethodA;
    functions.CallShortMethod = CallShortMethod;
    functions.CallShortMethodV = CallShortMethodV;
    functions.CallShortMethodA = CallShortMethodA;
    functions.CallStaticShortMethod = CallStaticShortMethod;
    functions.CallStaticShortMethodV = CallStaticShortMethodV;
    functions.CallStaticShortMethodA = CallStaticShortMethodA;
    functions.CallIntMethod = CallIntMethod;
    functions.CallIntMethodV = CallIntMethodV;
    functions.CallIntMethodA = CallIntMethodA;
    functions.CallStaticIntMethod = CallStaticIntMethod;
    functions.CallStaticIntMethodV = CallStaticIntMethodV;
    functions.CallStaticIntMethodA = CallStaticIntMethodA;
    functions.CallLongMethod = CallLongMethod;
    functions.CallLongMethodV = CallLongMethodV;
    functions.CallLongMethodA = CallLongMethodA;
    functions.CallStaticLongMethod = CallStaticLongMethod;
    functions.CallStaticLongMethodV = CallStaticLongMethodV;
    functions.CallStaticLongMethodA = CallStaticLongMethodA;
    functions.CallFloatMethod = CallFloatMethod;
    functions.CallFloatMethodV = CallFloatMethodV;
    functions.CallFloatMethodA = CallFloatMethodA;
    functions.CallStaticFloatMethod = CallStaticFloatMethod;
    functions.CallStaticFloatMethodV = CallStaticFloatMethodV;
    functions.CallStaticFloatMethodA = CallStaticFloatMethodA;
    functions.CallDoubleMethod = CallDoubleMethod;
    functions.CallDoubleMethodV = CallDoubleMethodV;
    functions.CallDoubleMethodA = CallDoubleMethodA;
    functions.CallStaticDoubleMethod = CallStaticDoubleMethod;
    functions.CallStaticDoubleMethodV = CallStaticDoubleMethodV;
    functions.CallStaticDoubleMethodA = CallStaticDoubleMethodA;
    functions.CallVoidMethod = CallVoidMethod;
    functions.CallVoidMethodV = CallVoidMethodV;
    functions.CallVoidMethodA = CallVoidMethodA;
    functions.CallStaticVoidMethod = CallStaticVoidMethod;
    functions.CallStaticVoidMethodV = CallStaticVoidMethodV;
    functions.CallStaticVoidMethodA = CallStaticVoidMethodA;
    functions.GetObjectField = GetObjectField;
    functions.SetObjectField = SetObjectField;
    functions.GetStaticObjectField = GetStaticObjectField;
    functions.SetStaticObjectField = SetStaticObjectField;
    functions.GetBooleanField = GetBooleanField;
    functions.SetBooleanField = SetBooleanField;
    functions.GetStaticBooleanField = GetStaticBooleanField;
    functions.SetStaticBooleanField = SetStaticBooleanField;
    functions.GetByteField = GetByteField;
    functions.SetByteField = SetByteField;
    functions.GetStaticByteField = GetStaticByteField;
    functions.SetStaticByteField = SetStaticByteField;
    functions.GetCharField = GetCharField;
    functions.SetCharField = SetCharField;
    functions.GetStaticCharField = GetStaticCharField;
    functions.SetStaticCharField = SetStaticCharField;
    functions.GetShortField = GetShortField;
    functions.SetShortField = SetShortField;
    functions.GetStaticShortField = GetStaticShortField;
    functions.SetStaticShortField = SetStaticShortField;
    functions.GetIntField = GetIntField;
    functions.SetIntField = SetIntField;
    functions.GetStaticIntField = GetStaticIntField;
    functions.SetStaticIntField = SetStaticIntField;
    functions.GetLongField = GetLongField;
    functions.SetLongField = SetLongField;
    functions.GetStaticLongField = GetStaticLongField;
    functions.SetStaticLongField = SetStaticLongField;
    functions.GetFloatField = GetFloatField;
    functions.SetFloatField = SetFloatField;
    functions.GetStaticFloatField = GetStaticFloatField;
    functions.SetStaticFloatField = SetStaticFloatField;
    functions.GetDoubleField = GetDoubleField;
    functions.SetDoubleField = SetDoubleField;
    functions.GetStaticDoubleField = GetStaticDoubleField;
    functions.SetStaticDoubleField = SetStaticDoubleField;
    functions.NewBooleanArray = NewBooleanArray;
    functions.GetBooleanArrayElements = GetBooleanArrayElements;
    functions.ReleaseBooleanArrayElements = ReleaseBooleanArrayElements;
    functions.GetBooleanArrayRegion = GetBooleanArrayRegion;
    functions.SetBooleanArrayRegion = SetBooleanArrayRegion;
    functions.NewByteArray = NewByteArray;
    functions.GetByteArrayElements = GetByteArrayElements;
    functions.ReleaseByteArrayElements = ReleaseByteArrayElements;
    functions.GetByteArrayRegion = GetByteArrayRegion;
    functions.SetByteArrayRegion = SetByteArrayRegion;
    functions.NewCharArray = NewCharArray;
    functions.GetCharArrayElements = GetCharArrayElements;
    functions.ReleaseCharArrayElements = ReleaseCharArrayElements;
    functions.GetCharArrayRegion = GetCharArrayRegion;
    functions.SetCharArrayRegion = SetCharArrayRegion;
    functions.NewShortArray = NewShortArray;
    functions.GetShortArrayElements = GetShortArrayElements;
    functions.ReleaseShortArrayElements = ReleaseShortArrayElements;
    functions.GetShortArrayRegion = GetShortArrayRegion;
    functions.SetShortArrayRegion = SetShortArrayRegion;
    functions.NewIntArray = NewIntArray;
    functions.GetIntArrayElements = GetIntArrayElements;
    functions.ReleaseIntArrayElements = ReleaseIntArrayElements;
    functions.GetIntArrayRegion = GetIntArrayRegion;
    functions.SetIntArrayRegion = SetIntArrayRegion;
    functions.NewLongArray = NewLongArray;
    functions.GetLongArrayElements = GetLongArrayElements;
    functions.ReleaseLongArrayElements = ReleaseLongArrayElements;
    functions.GetLongArrayRegion = GetLongArrayRegion;
    functions.SetLongArrayRegion = SetLongArrayRegion;
    functions.NewFloatArray = NewFloatArray;
    functions.GetFloatArrayElements = GetFloatArrayElements;
    functions.ReleaseFloatArrayElements = ReleaseFloatArrayElements;
    functions.GetFloatArrayRegion = GetFloatArrayRegion;
    functions.SetFloatArrayRegion = SetFloatArrayRegion;
    functions.NewDoubleArray = NewDoubleArray;
    functions.GetDoubleArrayElements = GetDoubleArrayElements;
    functions.ReleaseDoubleArrayElements = ReleaseDoubleArrayElements;
    functions.GetDoubleArrayRegion = GetDoubleArrayRegion;
    functions.SetDoubleArrayRegion = SetDoubleArrayRegion;
    functions.GetVersion = GetVersion;
    functions.FindClass = FindClass;
    functions.GetSuperclass = GetSuperclass;
    functions.IsAssignableFrom = IsAssignableFrom;
    functions.GetObjectClass = GetObjectClass;
    functions.IsInstanceOf = IsInstanceOf;
    functions.IsSameObject = IsSameObject;
    functions.Throw = Throw;
    functions.ThrowNew = ThrowNew;
    functions.ExceptionOccurred = ExceptionOccurred;
    functions.ExceptionCheck = ExceptionCheck;
    functions.ExceptionClear = ExceptionClear;
    functions.ExceptionDescribe = ExceptionDescribe;
    functions.FatalError = FatalError;
    functions.NewGlobalRef = NewGlobalRef;
    functions.DeleteGlobalRef = DeleteGlobalRef;
    functions.NewWeakGlobalRef = NewWeakGlobalRef;
    functions.DeleteWeakGlobalRef = DeleteWeakGlobalRef;
    functions.NewLocalRef = NewLocalRef;
    functions.DeleteLocalRef = DeleteLocalRef;
    functions.EnsureLocalCapacity = EnsureLocalCapacity;
    functions.PushLocalFrame = PushLocalFrame;
    functions.PopLocalFrame = PopLocalFrame;
    functions.GetMethodID = GetMethodID;
    functions.GetStaticMethodID = GetStaticMethodID;
    functions.GetFieldID = GetFieldID;
    functions.GetStaticFieldID = GetStaticFieldID;
    functions.NewObject = NewObject;
    functions.NewObjectV = NewObjectV;
    functions.NewObjectA = NewObjectA;
    functions.NewString = NewString;
    functions.GetStringLength = GetStringLength;
    functions.GetStringChars = GetStringChars;
    functions.ReleaseStringChars = ReleaseStringChars;
    functions.NewStringUTF = NewStringUTF;
    functions.GetStringUTFChars = GetStringUTFChars;
    functions.ReleaseStringUTFChars = ReleaseStringUTFChars;
    functions.GetStringUTFLength = GetStringUTFLength;
    functions.GetStringRegion = GetStringRegion;
    functions.GetStringUTFRegion = GetStringUTFRegion;
    functions.GetArrayLength = GetArrayLength;
    functions.NewObjectArray = NewObjectArray;
    functions.GetObjectArrayElement = GetObjectArrayElement;
    functions.SetObjectArrayElement = SetObjectArrayElement;
    functions.GetPrimitiveArrayCritical = GetPrimitiveArrayCritical;
    functions.ReleasePrimitiveArrayCritical = ReleasePrimitiveArrayCritical;
    functions.MonitorEnter = MonitorEnter;
    functions.MonitorExit = MonitorExit;
    functions.RegisterNatives = RegisterNatives;
    functions.UnregisterNatives = UnregisterNatives;
    functions.GetJavaVM = GetJavaVM;
    functions.GetStringCritical = GetStringChars;
    functions.ReleaseStringCritical = ReleaseStringChars;
    env = &functions;
    invocation.DestroyJavaVM = DestroyJavaVM;
    invocation.AttachCurrentThread = AttachCurrentThread;
    invocation.AttachCurrentThreadAsDaemon = AttachCurrentThread;
    invocation.DetachCurrentThread = DetachCurrentThread;
    invocation.GetEnv = GetEnv;
    vm = &invocation;
}

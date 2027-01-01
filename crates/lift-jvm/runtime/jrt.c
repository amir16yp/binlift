/* The runtime of lifted Java: objects, their collection, exceptions and the
 * native methods of the library. Portable; the system is behind host.h. */
#include "host.h"

void *calloc(size_t, size_t);
void *realloc(void *, size_t);
void free(void *);
void *malloc(size_t);
unsigned long strlen(const char *);
void *memmove(void *, const void *, size_t);
int strcmp(const char *, const char *);
double sin(double), cos(double), tan(double), atan(double), atan2(double, double);
double sqrt(double), pow(double, double), floor(double), ceil(double), exp(double), log(double);

typedef struct Class Class;
typedef struct Obj { Class *cls; struct Obj *next; uint32_t mark; int32_t hash; } Obj;
typedef struct { Obj h; int32_t length, pad; } Array;
typedef struct { int32_t selector; void *code; } Method;
struct Class {
    Class *super;
    const char *name;
    int32_t size, nrefs;
    const int32_t *refs;
    void **vtable;
    int32_t nmethods;
    const Method *methods;
    int32_t ninterfaces;
    Class **interfaces;
    int32_t kind, element_size; /* 1: array of references, 2: of primitives */
    Class *element;
    Obj *mirror;
    void *constructor, *values; /* what reflection calls */
    const char *members;        /* a line for each that reflection may reach */
    Obj *(*reflect)(int32_t, Obj *, Obj *);
    int32_t flags;
};
typedef struct { Obj h; Array *value; int32_t hash; } String;
typedef struct { Obj h; String *message; Obj *cause; String *trace; } Throwable;
typedef struct { Obj h; String *name; int64_t handle; } Mirror;
extern const struct Resource { const char *name; const uint8_t *data; int32_t length; } jrt_resources[];
extern const int jrt_resource_count;
void jrt_java_run(Obj *);
void jrt_java_uncaught(Obj *, Obj *);
Obj *jrt_java_main_thread(void);
void jrt_java_construct(void *, Obj *);
Obj *jrt_java_values(void *);

extern Class **jrt_classes;
extern int jrt_class_count;
extern Obj ***jrt_static_roots;
extern int jrt_static_root_count;
extern const struct { const uint16_t *text; int32_t length; } jrt_literal_table[];
extern const int jrt_literal_count;
void jrt_java_main(void);
void jrt_java_tick(void);
void jrt_java_event(int, int, int);
int jrt_java_alive(void);

Obj *jrt_exc;
typedef struct Frame { struct Frame *previous; int64_t count; const char *where; int64_t line; Obj *slots[]; } Frame;
Frame *jrt_frames;

/* ---- threads ----
 * One runs at a time; the host switches between them. The frames and the
 * pending exception of the one that runs are in the globals above, those of the
 * others here. Number 0 runs main, 1 the window's events and pictures. */
#define THREADS 256
static struct Thread { Obj *object; Frame *frames; Obj *exc; int used; } threads[THREADS];
static int current;
static int waiting_daemons(void);

#ifdef __wasm__
/* The C stack is in memory, and each thread has its own: a switch must leave
 * the stack pointer as it found it. */
static inline void *stack_pointer(void) {
    void *p;
    __asm__("global.get __stack_pointer\nlocal.set %0" : "=r"(p));
    return p;
}
static inline void set_stack_pointer(void *p) {
    __asm__ volatile("local.get %0\nglobal.set __stack_pointer" ::"r"(p));
}
#endif

static void pause_for(double millis) {
    int me = current;
    threads[me].frames = jrt_frames;
    threads[me].exc = jrt_exc;
#ifdef __wasm__
    void *stack = stack_pointer();
    host_yield(millis);
    set_stack_pointer(stack);
#else
    host_yield(millis);
#endif
    current = me;
    jrt_frames = threads[me].frames;
    jrt_exc = threads[me].exc;
}

static void enter(int id) {
    current = id;
    jrt_frames = threads[id].frames;
    jrt_exc = threads[id].exc;
}
static void leave_thread(void) {
    threads[current].frames = jrt_frames;
    threads[current].exc = jrt_exc;
}

void jrt_poll(void) {
    static unsigned turns;
    static double since;
    if (++turns & 1023) return;
    double now = host_millis();
    if (now - since < 4) return;
    pause_for(0);
    since = host_millis();
}

/* ---- memory ---- */

static struct { void *owner; int texture; } *owners;
static int nowners, cowners;

static Obj *objects;
static Obj **literals;
static Obj *temporaries[64];
static int ntemporaries;
static size_t allocated, threshold = 16 << 20;
static Obj **pending;
static size_t npending, cpending;

static size_t size_of(const Obj *o) {
    const Class *c = o->cls;
    if (!c->kind) return c->size;
    size_t each = c->kind == 1 ? sizeof(void *) : (size_t)c->element_size;
    return sizeof(Array) + each * ((const Array *)o)->length;
}

static void mark(Obj *o) {
    if (!o || o->mark) return;
    o->mark = 1;
    if (npending == cpending) {
        cpending = cpending ? cpending * 2 : 1024;
        pending = realloc(pending, cpending * sizeof *pending);
        if (!pending) host_fail("out of memory");
    }
    pending[npending++] = o;
}

#ifdef JRT_JNI
static void jni_mark(void);
#endif
static void mark_proxies(void);
static void collect(void) {
    for (int t = 0; t < THREADS; t++) {
        if (!threads[t].used && t != current) continue;
        mark(threads[t].object);
        if (t != current) mark(threads[t].exc);
        for (Frame *f = t == current ? jrt_frames : threads[t].frames; f; f = f->previous)
            for (int64_t i = 0; i < f->count; i++) mark(f->slots[i]);
    }
    for (int i = 0; i < jrt_static_root_count; i++) mark(*jrt_static_roots[i]);
    for (int i = 0; literals && i < jrt_literal_count; i++) mark(literals[i]);
    for (int i = 0; i < jrt_class_count; i++) mark(jrt_classes[i]->mirror);
    mark_proxies();
    for (int i = 0; i < ntemporaries; i++) mark(temporaries[i]);
    mark(jrt_exc);
#ifdef JRT_JNI
    jni_mark();
#endif
    while (npending) {
        Obj *o = pending[--npending];
        const Class *c = o->cls;
        if (c->kind == 1) {
            Array *a = (Array *)o;
            Obj **data = (Obj **)(a + 1);
            for (int32_t i = 0; i < a->length; i++) mark(data[i]);
        } else if (!c->kind) {
            /* Every class's offsets are of its own fields. */
            for (const Class *k = c; k; k = k->super)
                for (int32_t i = 0; i < k->nrefs; i++) mark(*(Obj **)((char *)o + k->refs[i]));
        }
    }
    for (int i = 0; i < nowners;) {
        if (((Obj *)owners[i].owner)->mark) i++;
        else {
            host_image_free(owners[i].texture);
            owners[i] = owners[--nowners];
        }
    }
    size_t live = 0;
    for (Obj **p = &objects; *p;) {
        Obj *o = *p;
        if (o->mark) {
            o->mark = 0;
            live += size_of(o);
            p = &o->next;
        } else {
            *p = o->next;
            free(o);
        }
    }
    allocated = 0;
    threshold = live > (16u << 20) ? live : 16u << 20;
}

static void jrt_throw(const char *name, const char *message);

static Obj *allocate(Class *c, size_t size) {
    static int32_t hashes;
    if (allocated > threshold) collect();
    Obj *o = calloc(1, size);
    if (!o) {
        collect();
        o = calloc(1, size);
        if (!o) host_fail("java.lang.OutOfMemoryError");
    }
    allocated += size;
    o->cls = c;
    o->hash = hashes += 0x9e3779b1u;
    o->next = objects;
    objects = o;
    return o;
}

Obj *jrt_new(Class *c) { return allocate(c, c->size); }

Obj *jrt_new_array(Class *c, int32_t n) {
    if (n < 0) {
        jrt_throw("java.lang.NegativeArraySizeException", 0);
        return 0;
    }
    size_t each = c->kind == 1 ? sizeof(void *) : (size_t)c->element_size;
    Array *a = (Array *)allocate(c, sizeof(Array) + each * n);
    a->length = n;
    return &a->h;
}

Obj *jrt_new_multi(Class *c, int32_t dimensions, const int32_t *lengths) {
    Obj *o = jrt_new_array(c, lengths[0]);
    if (!o || dimensions < 2) return o;
    temporaries[ntemporaries++] = o;
    for (int32_t i = 0; i < lengths[0] && !jrt_exc; i++)
        ((Obj **)((Array *)o + 1))[i] = jrt_new_multi(c->element, dimensions - 1, lengths + 1);
    ntemporaries--;
    return o;
}

Obj *jrt_clone(Obj *o) {
    size_t size = size_of(o);
    Obj *copy = allocate(o->cls, size);
    memmove((char *)copy + sizeof(Obj), (char *)o + sizeof(Obj), size - sizeof(Obj));
    return copy;
}

/* ---- classes ---- */

static Class *find_class(const char *name) {
    for (int i = 0; i < jrt_class_count; i++)
        if (!strcmp(jrt_classes[i]->name, name)) return jrt_classes[i];
    host_fail(name);
}

static int assignable(const Class *from, const Class *to) {
    if (from == to) return 1;
    if (from->kind && to->kind) {
        if (!strcmp(from->name, to->name)) return 1;
        return from->kind == 1 && to->kind == 1 && assignable(from->element, to->element);
    }
    for (int i = 0; i < from->ninterfaces; i++)
        if (from->interfaces[i] == to) return 1;
    for (const Class *c = from->super; c; c = c->super)
        if (c == to) return 1;
    return 0;
}

int32_t jrt_instanceof(const Obj *o, const Class *c) { return o && c && assignable(o->cls, c); }

void *jrt_lookup(const Obj *o, int32_t selector) {
    const Method *m = o->cls->methods;
    for (int low = 0, high = o->cls->nmethods; low < high;) {
        int mid = (low + high) / 2;
        if (m[mid].selector == selector) return m[mid].code;
        if (m[mid].selector < selector) low = mid + 1; else high = mid;
    }
    jrt_throw("java.lang.UnsatisfiedLinkError", "no such method");
    return 0;
}

/* ---- strings ---- */

static String *new_string(const uint16_t *text, int32_t n) {
    Array *a = (Array *)jrt_new_array(find_class("[C"), n);
    memmove(a + 1, text, (size_t)n * 2);
    temporaries[ntemporaries++] = &a->h;
    String *s = (String *)jrt_new(find_class("java.lang.String"));
    s->value = a;
    ntemporaries--;
    return s;
}

static String *new_ascii(const char *text) {
    uint16_t wide[256];
    int n = 0;
    while (text[n] && n < 256) wide[n] = (unsigned char)text[n], n++;
    return new_string(wide, n);
}

static const uint16_t *chars(const String *s) { return (const uint16_t *)(s->value + 1); }

Obj *jrt_literal(int32_t n) {
    if (!literals) literals = calloc(jrt_literal_count, sizeof *literals);
    if (!literals[n]) literals[n] = &new_string(jrt_literal_table[n].text, jrt_literal_table[n].length)->h;
    return literals[n];
}

Obj *jrt_mirror(Class *c) {
    if (!c->mirror) {
        c->mirror = jrt_new(find_class("java.lang.Class"));
        ((Mirror *)c->mirror)->handle = (intptr_t)c;
        String *name = new_ascii(c->name);
        ((Mirror *)c->mirror)->name = name;
    }
    return c->mirror;
}

/* ---- exceptions ---- */

static char *number(char *at, int64_t v);
static String *trace(void) {
    static char text[4096];
    char *at = text, *end = text + sizeof text - 300;
    int skipping = 1;
    for (Frame *f = jrt_frames; f && at < end; f = f->previous) {
        const char *w = f->where;
        if (!w) continue;
        /* Nor what the JDK would not show: lambdas' classes and the start of a thread. */
        if (__builtin_strstr(w, "$$site") || !__builtin_strncmp(w, "java.lang.Thread.runThread", 26)) continue;
        /* Not the constructors of the exception itself. */
        if (skipping) {
            const char *p = w;
            while (*p && !(p[0] == '.' && p[1] == '<' && p[2] == 'i')) p++;
            int thrown = 0;
            if (*p)
                for (const char *q = w; q < p; q++)
                    thrown |= !__builtin_strncmp(q, "Exception", 9) || !__builtin_strncmp(q, "Error", 5) || !__builtin_strncmp(q, "Throwable", 9);
            if (thrown || !__builtin_strncmp(w, "java.lang.Throwable.", 20)) continue;
            skipping = 0;
        }
        for (const char *s = "\tat "; *s;) *at++ = *s++;
        for (int n = 0; w[n] && n < 200; n++) *at++ = w[n];
        if (f->line) *at++ = ':', at = number(at, f->line);
        *at++ = ')';
        *at++ = '\n';
    }
    *at = 0;
    uint16_t *wide = calloc(at - text + 1, 2);
    for (int i = 0; i < at - text; i++) wide[i] = (unsigned char)text[i];
    String *s = new_string(wide, (int32_t)(at - text));
    free(wide);
    return s;
}

static void jrt_throw(const char *name, const char *message) {
    jrt_exc = jrt_new(find_class(name));
    if (message) {
        String *s = new_ascii(message);
        ((Throwable *)jrt_exc)->message = s;
    }
    String *where = trace();
    ((Throwable *)jrt_exc)->trace = where;
}

void jrt_throw_null(void) { jrt_throw("java.lang.NullPointerException", 0); }
void jrt_throw_arithmetic(void) { jrt_throw("java.lang.ArithmeticException", "/ by zero"); }
void jrt_throw_cast(void) { jrt_throw("java.lang.ClassCastException", 0); }
void jrt_abstract(void) { jrt_throw("java.lang.UnsatisfiedLinkError", "abstract method"); }

static char *number(char *at, int64_t v) {
    char digits[24];
    int n = 0;
    uint64_t u = v < 0 ? -(uint64_t)v : (uint64_t)v;
    do digits[n++] = '0' + u % 10; while (u /= 10);
    if (v < 0) *at++ = '-';
    while (n) *at++ = digits[--n];
    *at = 0;
    return at;
}

void jrt_throw_index(int32_t index, int32_t length) {
    char text[64], *at = text;
    for (const char *s = "Index "; *s;) *at++ = *s++;
    at = number(at, index);
    for (const char *s = " out of bounds for length "; *s;) *at++ = *s++;
    number(at, length);
    jrt_throw("java.lang.ArrayIndexOutOfBoundsException", text);
}

void jrt_missing(int32_t literal) {
    jrt_exc = jrt_new(find_class("java.lang.UnsatisfiedLinkError"));
    Obj *what = jrt_literal(literal);
    ((Throwable *)jrt_exc)->message = (String *)what;
}

/* An exception that nothing caught ends what was running, as a thread ends. */
static void report(void) {
    if (!jrt_exc) return;
    Obj *e = jrt_exc;
    jrt_exc = 0;
    temporaries[ntemporaries++] = e;
    jrt_java_uncaught(threads[current].object, e);
    ntemporaries--;
    jrt_exc = 0;
}

static int others_running(void) {
    for (int t = 2; t < THREADS; t++)
        if (threads[t].used) return 1;
    return 0;
}

static int main_done, main_failed;
void jrt_start(void) {
    threads[0].used = threads[1].used = 1;
    current = 0;
    Obj *main_thread = jrt_java_main_thread();
    threads[0].object = threads[1].object = main_thread;
    jrt_java_main();
    main_failed = jrt_exc != 0;
    report();
    main_done = 1;
    threads[0].used = 0;
    if (jrt_graphical) {
        leave_thread();
        return;
    }
    while (others_running() && !waiting_daemons()) pause_for(1);
    threads[0].used = 1;
    host_exit(main_failed);
}
#ifdef __wasm__
/* The stack of the window's thread. */
void *jrt_ui_stack(void) {
    static __attribute__((aligned(16))) char stack[1 << 20];
    return stack + sizeof stack;
}
#endif
void jrt_thread_main(int id) {
    enter(id);
    jrt_java_run(threads[id].object);
    report();
    threads[id].used = 0;
    threads[id].object = 0;
    threads[id].frames = 0;
}
void jrt_frame(void) { enter(1); jrt_java_tick(); report(); leave_thread(); }
void jrt_event(int type, int a, int b) { enter(1); jrt_java_event(type, a, b); report(); leave_thread(); }
int jrt_alive(void) {
    enter(1);
    int alive = jrt_java_alive() || !main_done || (others_running() && !waiting_daemons());
    report();
    leave_thread();
    /* As the JDK ends: with 1, if `main` threw and left nothing running. */
    if (!alive && main_failed) host_exit(1);
    return alive;
}

/* ---- monitors ---- */

static struct Lock { Obj *object; int owner, count; } locks[256];
static struct Waiter { Obj *object; int notified; } waiters[THREADS];

static struct Lock *lock_of(Obj *o) {
    struct Lock *unused = 0;
    for (int i = 0; i < 256; i++) {
        if (locks[i].count && locks[i].object == o) return &locks[i];
        if (!locks[i].count && !unused) unused = &locks[i];
    }
    if (!unused) host_fail("too many monitors are held");
    unused->object = o;
    return unused;
}
static void acquire(Obj *o, int count) {
    struct Lock *l;
    while ((l = lock_of(o))->count && l->owner != current) pause_for(0.1);
    l->owner = current;
    l->count += count;
}
void jrt_lock(Obj *o) {
    /* The frames and exception stay as they are when nobody else has it. */
    acquire(o, 1);
}
void jrt_unlock(Obj *o) {
    struct Lock *l = lock_of(o);
    if (l->count && l->owner == current) l->count--;
}
void J_java_lang_Object_notifyAll(Obj *o) {
    for (int t = 0; t < THREADS; t++)
        if (waiters[t].object == o) waiters[t].notified = 1;
}
void J_java_lang_Object_notify(Obj *o) {
    for (int t = 0; t < THREADS; t++)
        if (waiters[t].object == o && !waiters[t].notified) {
            waiters[t].notified = 1;
            return;
        }
}
void J_java_lang_Object_wait0(Obj *o, int64_t millis) {
    struct Lock *l = lock_of(o);
    if (!l->count || l->owner != current) {
        jrt_throw("java.lang.IllegalMonitorStateException", 0);
        return;
    }
    int count = l->count, me = current;
    l->count = 0;
    waiters[me] = (struct Waiter){o, 0};
    double until = host_millis() + millis;
    while (!waiters[me].notified && (!millis || host_millis() < until)) {
        /* An interrupted thread stops waiting; Java looks at why. */
        if (*((int8_t *)threads[me].object + sizeof(Obj))) break;
        pause_for(0.5);
    }
    waiters[me].object = 0;
    acquire(o, count);
}

/* ---- java.lang ---- */

int32_t J_java_lang_Object_hashCode(Obj *o) { return o->hash & 0x7fffffff; }
Obj *J_java_lang_Object_getClass(Obj *o) { return jrt_mirror(o->cls); }
int32_t J_java_lang_Runtime_hash(Obj *o) { return o->hash & 0x7fffffff; }
int64_t J_java_lang_System_currentTimeMillis(void) { return (int64_t)host_millis(); }
void J_java_lang_System_exit(int32_t code) { host_exit(code); }
void J_java_lang_Thread_sleep0(int64_t millis) { pause_for((double)millis); }
void J_java_lang_Thread_start0(Obj *t) {
    for (int id = 2; id < THREADS; id++)
        if (!threads[id].used) {
            threads[id] = (struct Thread){t, 0, 0, 1};
#ifdef __wasm__
            /* Kept for the next thread with this number. */
            static char *stacks[THREADS];
            if (!stacks[id] && !(stacks[id] = calloc(1, 1 << 19))) host_fail("out of memory");
            host_thread_start(id, stacks[id] + (1 << 19));
#else
            host_thread_start(id, 0);
#endif
            return;
        }
    jrt_throw("java.lang.OutOfMemoryError", "too many threads");
}
Obj *J_java_lang_Thread_currentThread(void) { return threads[current].object; }

/* The first fields of Thread: interrupted, then daemon. */
static int waiting_daemons(void) {
    for (int t = 2; t < THREADS; t++)
        if (threads[t].used && !*((int8_t *)threads[t].object + sizeof(Obj) + 1)) return 0;
    return 1;
}

/* ---- reflection and resources ---- */

static Class *handle_of(Obj *mirror) { return (Class *)(intptr_t)((Mirror *)mirror)->handle; }
Obj *J_java_lang_Class_forName0(String *name) {
    char text[256];
    int n = name->value->length;
    if (n > 255) return 0;
    for (int i = 0; i < n; i++) text[i] = (char)chars(name)[i];
    text[n] = 0;
    for (int i = 0; i < jrt_class_count; i++)
        if (!strcmp(jrt_classes[i]->name, text)) return jrt_mirror(jrt_classes[i]);
    return 0;
}
Obj *J_java_lang_Class_newInstance0(Obj *mirror) {
    Class *c = handle_of(mirror);
    if (!c->constructor) return 0;
    Obj *o = jrt_new(c);
    temporaries[ntemporaries++] = o;
    jrt_java_construct(c->constructor, o);
    ntemporaries--;
    return o;
}
Obj *J_java_lang_Class_getEnumConstants(Obj *mirror) {
    Class *c = handle_of(mirror);
    return c->values ? jrt_java_values(c->values) : 0;
}
Obj *J_java_lang_Class_getSuperclass(Obj *mirror) {
    Class *c = handle_of(mirror);
    return c->super ? jrt_mirror(c->super) : 0;
}
int32_t J_java_lang_Class_isInstance(Obj *mirror, Obj *o) { return jrt_instanceof(o, handle_of(mirror)); }
int32_t J_java_lang_Class_isAssignableFrom(Obj *mirror, Obj *from) { return assignable(handle_of(from), handle_of(mirror)); }
String *J_java_lang_Class_resourceNames(void) {
    int n = 0;
    for (int i = 0; i < jrt_resource_count; i++) n += (int)strlen(jrt_resources[i].name) + 1;
    uint16_t *wide = malloc((size_t)n * 2 + 2);
    int at = 0;
    for (int i = 0; i < jrt_resource_count; i++) {
        for (const char *r = jrt_resources[i].name; *r; r++) wide[at++] = (unsigned char)*r;
        wide[at++] = '\n';
    }
    String *s = new_string(wide, at);
    free(wide);
    return s;
}

Obj *J_java_lang_Class_resource(String *name) {
    for (int i = 0; i < jrt_resource_count; i++) {
        const char *r = jrt_resources[i].name;
        int n = name->value->length, k = 0;
        while (k < n && r[k] && (uint16_t)(unsigned char)r[k] == chars(name)[k]) k++;
        if (k == n && !r[k]) {
            Array *a = (Array *)jrt_new_array(find_class("[B"), jrt_resources[i].length);
            memmove(a + 1, jrt_resources[i].data, jrt_resources[i].length);
            return &a->h;
        }
    }
    return 0;
}
Obj *J_java_lang_Class_members(Obj *mirror) {
    const char *list = handle_of(mirror)->members;
    if (!list) return 0;
    int n = 0;
    while (list[n]) n++;
    uint16_t *wide = malloc((size_t)n * 2 + 2);
    for (int i = 0; i < n; i++) wide[i] = (unsigned char)list[i];
    String *s = new_string(wide, n);
    free(wide);
    return (Obj *)s;
}
Obj *J_java_lang_Class_invoke(Obj *mirror, int32_t index, Obj *self, Obj *args) {
    return handle_of(mirror)->reflect(index, self, args);
}
int32_t J_java_lang_Class_getModifiers(Obj *mirror) { return handle_of(mirror)->flags & ~0x20; }
Obj *J_java_lang_Class_component(Obj *mirror) {
    Class *c = handle_of(mirror);
    return c->element ? jrt_mirror(c->element) : 0;
}
Obj *J_java_lang_Class_getInterfaces(Obj *mirror) {
    Class *c = handle_of(mirror);
    Obj *all = jrt_new_array(find_class("[Ljava.lang.Class;"), c->ninterfaces);
    temporaries[ntemporaries++] = all;
    for (int i = 0; i < c->ninterfaces; i++) ((Obj **)((Array *)all + 1))[i] = jrt_mirror(c->interfaces[i]);
    ntemporaries--;
    return all;
}
/* ---- proxies: a class is made here for each set of interfaces asked for ---- */

static Class **proxies;
static Class ***asked; /* the interfaces each was made for */
static int *nasked;
static int nproxies;

static void mark_proxies(void) {
    for (int i = 0; i < nproxies; i++) mark(proxies[i]->mirror);
}
Obj *J_java_lang_reflect_Proxy_make(Obj *interfaces) {
    int n = ((Array *)interfaces)->length;
    Obj **mirrors = (Obj **)((Array *)interfaces + 1);
    for (int i = 0; i < nproxies; i++) {
        if (nasked[i] != n) continue;
        int k = 0;
        while (k < n && asked[i][k] == handle_of(mirrors[k])) k++;
        if (k == n) return jrt_new(proxies[i]);
    }
    Class *base = find_class("java.lang.reflect.Proxy");
    Class **of = malloc((size_t)(n + 1) * sizeof *of), **one = malloc((size_t)(n + 1) * sizeof *one);
    int total = 0;
    for (int k = 0; k < n; k++) {
        of[k] = handle_of(mirrors[k]);
        one[k] = 0;
        const char *want = of[k]->name;
        for (int i = 0; i < jrt_class_count && !one[k]; i++) {
            const char *a = jrt_classes[i]->name, *b = want;
            while (*b && *a == *b) a++, b++;
            const char *rest = "$$Proxy";
            while (!*b && *rest && *a == *rest) a++, rest++;
            if (!*b && !*rest && !*a) one[k] = jrt_classes[i];
        }
        if (!one[k]) { free(of); free(one); return 0; }
        total += one[k]->nmethods;
    }
    Class *c = malloc(sizeof *c);
    *c = n ? *one[0] : *base;
    c->super = base;
    /* What it is an instance of: each one's interface and all that those extend. */
    int most = 0, count_of = 0;
    for (int k = 0; k < n; k++) most += one[k]->ninterfaces;
    Class **every = malloc((size_t)(most + 1) * sizeof *every);
    for (int k = 0; k < n; k++)
        for (int i = 0; i < one[k]->ninterfaces; i++) {
            int at = 0;
            while (at < count_of && every[at] != one[k]->interfaces[i]) at++;
            if (at == count_of) every[count_of++] = one[k]->interfaces[i];
        }
    c->interfaces = every;
    c->ninterfaces = count_of;
    c->mirror = 0;
    c->flags = 0x11;
    if (n > 1) {
        /* Every interface's methods, in the order of their selectors. */
        Method *all = malloc((size_t)total * sizeof *all);
        int count = 0;
        for (int k = 0; k < n; k++)
            for (int i = 0; i < one[k]->nmethods; i++) {
                Method m = one[k]->methods[i];
                int at = 0;
                while (at < count && all[at].selector < m.selector) at++;
                if (at < count && all[at].selector == m.selector) continue;
                for (int j = count++; j > at; j--) all[j] = all[j - 1];
                all[at] = m;
            }
        c->methods = all;
        c->nmethods = count;
    }
    free(one);
    proxies = realloc(proxies, (size_t)(nproxies + 1) * sizeof *proxies);
    asked = realloc(asked, (size_t)(nproxies + 1) * sizeof *asked);
    nasked = realloc(nasked, (size_t)(nproxies + 1) * sizeof *nasked);
    asked[nproxies] = of;
    nasked[nproxies] = n;
    proxies[nproxies++] = c;
    return jrt_new(c);
}

Obj *J_java_lang_reflect_Notes_newArray(String *descriptor, int32_t n) {
    const uint16_t *d = chars(descriptor);
    int length = descriptor->value->length;
    for (int i = 0; i < jrt_class_count; i++) {
        const char *name = jrt_classes[i]->name;
        int k = 0;
        while (k < length && name[k] && (uint16_t)(unsigned char)name[k] == (d[k] == '/' ? '.' : d[k])) k++;
        if (k == length && !name[k]) return jrt_new_array(jrt_classes[i], n);
    }
    return 0;
}

String *J_java_lang_Throwable_trace(void) { return trace(); }

void J_java_lang_System_arraycopy(Obj *from, int32_t at, Obj *to, int32_t into, int32_t n) {
    if (!from || !to) { jrt_throw_null(); return; }
    if (!from->cls->kind || from->cls->kind != to->cls->kind
        || (from->cls->kind == 2 && strcmp(from->cls->name, to->cls->name))) {
        jrt_throw("java.lang.ArrayStoreException", 0);
        return;
    }
    Array *a = (Array *)from, *b = (Array *)to;
    if (at < 0 || into < 0 || n < 0 || at > a->length - n || into > b->length - n) {
        jrt_throw("java.lang.ArrayIndexOutOfBoundsException", "arraycopy");
        return;
    }
    size_t each = from->cls->kind == 1 ? sizeof(void *) : (size_t)from->cls->element_size;
    memmove((char *)(b + 1) + each * into, (char *)(a + 1) + each * at, each * n);
}

void J_java_io_PrintStream_console(int32_t fd, String *s) { host_write(fd, chars(s), s->value->length); }

double J_java_lang_Math_sin(double a) { return sin(a); }
double J_java_lang_Math_cos(double a) { return cos(a); }
double J_java_lang_Math_tan(double a) { return tan(a); }
double J_java_lang_Math_atan(double a) { return atan(a); }
double J_java_lang_Math_atan2(double y, double x) { return atan2(y, x); }
double J_java_lang_Math_sqrt(double a) { return sqrt(a); }
double J_java_lang_Math_pow(double a, double b) { return pow(a, b); }
double J_java_lang_Math_floor(double a) { return floor(a); }
double J_java_lang_Math_ceil(double a) { return ceil(a); }
double J_java_lang_Math_exp(double a) { return exp(a); }
double J_java_lang_Math_log(double a) { return log(a); }

/* As Java writes numbers: plain from 10^-3 to 10^7, else with an exponent, and
 * always with a digit after the point. */
static String *decimal(double v, int single) {
    char out[64], *at = out, e[48], digits[24];
    if (v != v) return new_ascii("NaN");
    if (__builtin_signbit(v)) *at++ = '-', v = -v;
    if (v > 1.7976931348623157e308) {
        for (const char *s = "Infinity"; *s;) *at++ = *s++;
        *at = 0;
        return new_ascii(out);
    }
    int n = 0, exponent = 0, negative = 0;
    const char *s = e;
    if (v == 0) digits[n++] = '0';
    else {
        host_exponential(v, single, e);
        for (; *s && *s != 'e'; s++)
            if (*s != '.') digits[n++] = *s;
        if (*s == 'e') s++;
        if (*s == '-') negative = 1, s++; else if (*s == '+') s++;
        while (*s) exponent = exponent * 10 + *s++ - '0';
        if (negative) exponent = -exponent;
        while (n > 1 && digits[n - 1] == '0') n--;
    }
    int scientific = v != 0 && (exponent < -3 || exponent >= 7);
    int point = scientific ? 0 : exponent;
    if (point < 0) {
        *at++ = '0', *at++ = '.';
        for (int i = point + 1; i < 0; i++) *at++ = '0';
        for (int i = 0; i < n; i++) *at++ = digits[i];
    } else {
        for (int i = 0; i <= point; i++) *at++ = i < n ? digits[i] : '0';
        *at++ = '.';
        if (point + 1 >= n) *at++ = '0';
        for (int i = point + 1; i < n; i++) *at++ = digits[i];
    }
    *at = 0;
    if (scientific) *at++ = 'E', number(at, exponent);
    return new_ascii(out);
}
String *J_java_lang_Double_toString(double v) { return decimal(v, 0); }
String *J_java_lang_Float_toString(float v) { return decimal(v, 1); }
double J_java_lang_Double_parseDouble(String *s) {
    double v = 0;
    if (!s) jrt_throw_null();
    else if (!host_parse(chars(s), s->value->length, &v)) jrt_throw("java.lang.NumberFormatException", "not a number");
    return v;
}

/* A call to the host during which it may let other threads run. */
#ifdef __wasm__
#define STACK_KEEP void *stack = stack_pointer();
#define STACK_BACK set_stack_pointer(stack);
#else
#define STACK_KEEP
#define STACK_BACK
#endif
#define AWAY(call)                      \
    do {                                \
        int me = current;               \
        threads[me].frames = jrt_frames; \
        threads[me].exc = jrt_exc;      \
        STACK_KEEP                      \
        call;                           \
        STACK_BACK                      \
        current = me;                   \
        jrt_frames = threads[me].frames; \
        jrt_exc = threads[me].exc;      \
    } while (0)

/* ---- java.awt: triangles, gathered into batches for the host ---- */

static Vertex *vertices;
static int nvertices, cvertices;
static Batch *batches;
static int nbatches, cbatches;

static Vertex *room(int texture, int left, int top, int right, int bottom, int n) {
    Batch *b = nbatches ? &batches[nbatches - 1] : 0;
    /* A triangle of one colour can go with any picture. */
    if (!b || (texture && b->texture != texture) || b->left != left || b->top != top || b->right != right || b->bottom != bottom) {
        if (nbatches == cbatches) batches = realloc(batches, (cbatches = cbatches ? cbatches * 2 : 64) * sizeof *batches);
        batches[nbatches++] = (Batch){texture, left, top, right, bottom, nvertices, 0};
        b = &batches[nbatches - 1];
    }
    while (nvertices + n > cvertices)
        vertices = realloc(vertices, (cvertices = cvertices ? cvertices * 2 : 4096) * sizeof *vertices);
    b->count += n;
    nvertices += n;
    return &vertices[nvertices - n];
}

void J_java_awt_Graphics_triangle(float x0, float y0, int32_t c0, float x1, float y1, int32_t c1, float x2, float y2, int32_t c2, int32_t l, int32_t t, int32_t r, int32_t b) {
    Vertex *v = room(0, l, t, r, b, 3);
    v[0] = (Vertex){x0, y0, -1, -1, c0};
    v[1] = (Vertex){x1, y1, -1, -1, c1};
    v[2] = (Vertex){x2, y2, -1, -1, c2};
}

void J_java_awt_Graphics_textured(int32_t texture, float x0, float y0, float u0, float v0, float x1, float y1, float u1, float v1,
                                  float x2, float y2, float u2, float v2, int32_t argb, int32_t l, int32_t t, int32_t r, int32_t b) {
    Vertex *v = room(texture, l, t, r, b, 3);
    v[0] = (Vertex){x0, y0, u0, v0, argb};
    v[1] = (Vertex){x1, y1, u1, v1, argb};
    v[2] = (Vertex){x2, y2, u2, v2, argb};
}

static int32_t *ints_of(Obj *a) { return (int32_t *)((Array *)a + 1); }

int32_t J_java_awt_Graphics_textTexture(String *s, int32_t size, int32_t style, Obj *info) {
    int w, h, baseline;
    int texture = host_text_image(chars(s), s->value->length, size, style, &w, &h, &baseline);
    ints_of(info)[0] = w, ints_of(info)[1] = h, ints_of(info)[2] = baseline;
    return texture;
}

Obj *J_java_awt_Graphics_textPixels(String *s, int32_t size, int32_t style, Obj *info) {
    int w, h, baseline;
    host_text_pixels(chars(s), s->value->length, size, style, 0, &w, &h, &baseline);
    Obj *pixels = jrt_new_array(find_class("[I"), w * h);
    host_text_pixels(chars(s), s->value->length, size, style, (uint32_t *)ints_of(pixels), &w, &h, &baseline);
    ints_of(info)[0] = w, ints_of(info)[1] = h, ints_of(info)[2] = baseline;
    return pixels;
}

/* The textures of images, each freed when its image is no longer held. */
int32_t J_java_awt_image_BufferedImage_upload(int32_t texture, Obj *data, int32_t w, int32_t h, Obj *owner) {
    int made = host_image_texture(texture, (const uint32_t *)ints_of(data), w, h);
    if (!texture) {
        if (nowners == cowners) owners = realloc(owners, (cowners = cowners ? cowners * 2 : 64) * sizeof *owners);
        owners[nowners].owner = owner;
        owners[nowners++].texture = made;
    }
    return made;
}

Obj *J_java_awt_image_BufferedImage_decode(Obj *bytes, Obj *size) {
    if (!bytes) { jrt_throw_null(); return 0; }
    int w = 0, h = 0, request = 0;
    /* The others run while the system decodes. */
    AWAY(request = host_image_decode((const uint8_t *)((Array *)bytes + 1), ((Array *)bytes)->length, &w, &h));
    if (request <= 0 || w <= 0 || h <= 0) return 0;
    Obj *pixels = jrt_new_array(find_class("[I"), w * h);
    host_image_pixels(request, (uint32_t *)ints_of(pixels));
    ints_of(size)[0] = w, ints_of(size)[1] = h;
    return pixels;
}

int32_t J_javax_swing_JOptionPane_dialog(String *title, String *message, Obj *buttons, Obj *input) {
    /* The buttons' names with a newline between. */
    static uint16_t names[512];
    int n = 0;
    for (int i = 0; i < ((Array *)buttons)->length; i++) {
        String *b = ((String **)((Array *)buttons + 1))[i];
        if (i && n < 511) names[n++] = '\n';
        for (int k = 0; b && k < b->value->length && n < 511; k++) names[n++] = chars(b)[k];
    }
    int answer = -1;
    uint16_t *into = input ? (uint16_t *)((Array *)input + 1) : 0;
    AWAY(answer = host_dialog(title ? chars(title) : 0, title ? title->value->length : 0, chars(message), message->value->length,
                              names, n, into, input ? ((Array *)input)->length - 1 : 0));
    return answer;
}

Obj *J_javax_sound_sampled_AudioSystem_decode(Obj *bytes, Obj *how) {
    int rate = 0, channels = 0, frames = 0, request = 0;
    AWAY(request = host_sound_decode((const uint8_t *)((Array *)bytes + 1), ((Array *)bytes)->length, &rate, &channels, &frames));
    if (request <= 0 || channels <= 0 || frames <= 0) return 0;
    Obj *samples = jrt_new_array(find_class("[S"), frames * channels);
    host_sound_samples(request, (int16_t *)((Array *)samples + 1));
    ints_of(how)[0] = rate, ints_of(how)[1] = channels;
    return samples;
}
void J_javax_sound_midi_HostSynthesizer_send(int32_t status, int32_t first, int32_t second) { host_midi(status, first, second); }
int32_t J_javax_sound_sampled_Voice_open(int32_t rate, int32_t channels) { return host_audio_open(rate, channels); }
void J_javax_sound_sampled_Voice_queue(int32_t voice, Obj *samples, int32_t from, int32_t frames, int32_t loops, float volume) {
    if (!samples || frames <= 0) return;
    const int16_t *data = (const int16_t *)((Array *)samples + 1);
    /* `from` is in frames, and the array has every channel. */
    int channels = host_audio_channels(voice);
    if ((int64_t)(from + (int64_t)frames) * channels > ((Array *)samples)->length) return;
    host_audio_queue(voice, data + (size_t)from * channels, frames, loops, volume);
}
void J_javax_sound_sampled_Voice_stop(int32_t voice, int32_t close) { host_audio_stop(voice, close); }
int32_t J_javax_sound_sampled_Voice_pending(int32_t voice) { return host_audio_pending(voice); }

int32_t J_java_awt_Graphics_textWidth(String *s, int32_t size, int32_t style) {
    return s ? host_text_width(chars(s), s->value->length, size, style) : 0;
}
void J_java_awt_Toolkit_open(String *title, int32_t w, int32_t h) {
    host_open(title ? chars(title) : 0, title ? title->value->length : 0, w, h);
}
void J_java_awt_Toolkit_present(void) {
    host_present(vertices, nvertices, batches, nbatches);
    nvertices = nbatches = 0;
}

/* ---- bits ---- */

int64_t J_java_lang_Double_doubleToLongBits(double v) {
    if (v != v) return 0x7ff8000000000000LL;
    int64_t b;
    __builtin_memcpy(&b, &v, 8);
    return b;
}
double J_java_lang_Double_longBitsToDouble(int64_t b) {
    double v;
    __builtin_memcpy(&v, &b, 8);
    return v;
}
int32_t J_java_lang_Float_floatToIntBits(float v) {
    if (v != v) return 0x7fc00000;
    int32_t b;
    __builtin_memcpy(&b, &v, 4);
    return b;
}
float J_java_lang_Float_intBitsToFloat(int32_t b) {
    float v;
    __builtin_memcpy(&v, &b, 4);
    return v;
}
Obj *J_java_util_Arrays_blank(Obj *like, int32_t n) { return jrt_new_array(like->cls, n); }

/* ---- files and the network ---- */

/* A Java string as UTF-8, in one of a few buffers. */
static const char *utf8(const String *s) {
    static char buffers[2][4096];
    static int next;
    char *out = buffers[next ^= 1], *at = out;
    const uint16_t *c = chars(s);
    for (int i = 0; i < s->value->length && at < out + 4090; i++) {
        uint32_t v = c[i];
        if (v >= 0xd800 && v < 0xdc00 && i + 1 < s->value->length) v = 0x10000 + ((v - 0xd800) << 10) + (c[++i] - 0xdc00);
        if (v < 0x80) *at++ = (char)v;
        else if (v < 0x800) *at++ = (char)(0xc0 | v >> 6), *at++ = (char)(0x80 | (v & 63));
        else if (v < 0x10000) *at++ = (char)(0xe0 | v >> 12), *at++ = (char)(0x80 | ((v >> 6) & 63)), *at++ = (char)(0x80 | (v & 63));
        else *at++ = (char)(0xf0 | v >> 18), *at++ = (char)(0x80 | ((v >> 12) & 63)), *at++ = (char)(0x80 | ((v >> 6) & 63)), *at++ = (char)(0x80 | (v & 63));
    }
    *at = 0;
    return out;
}
static uint8_t *bytes_of(Obj *a) { return (uint8_t *)((Array *)a + 1); }
static int within(Obj *a, int32_t off, int32_t n) {
    if (!a) { jrt_throw_null(); return 0; }
    if (off < 0 || n < 0 || off > ((Array *)a)->length - n) {
        jrt_throw("java.lang.ArrayIndexOutOfBoundsException", 0);
        return 0;
    }
    return 1;
}

int32_t J_java_io_Host_kind(String *path) { return host_file_kind(utf8(path)); }
Obj *J_java_io_Host_read(String *path) {
    int n = host_file_size(utf8(path));
    if (n < 0) return 0;
    Obj *a = jrt_new_array(find_class("[B"), n);
    if (!host_file_read(utf8(path), bytes_of(a), n)) return 0;
    return a;
}
int32_t J_java_io_Host_write(String *path, Obj *data, int32_t n, int32_t append) {
    return within(data, 0, n) && host_file_write(utf8(path), bytes_of(data), n, append);
}
int32_t J_java_io_Host_delete(String *path) { return host_file_delete(utf8(path)); }
int32_t J_java_io_Host_mkdir(String *path) { return host_file_mkdir(utf8(path)); }
String *J_java_io_Host_list(String *path) {
    int n = host_file_list(utf8(path), 0, 0);
    if (n < 0) return 0;
    char *text = calloc(n + 1, 1);
    host_file_list(utf8(path), text, n);
    uint16_t *wide = calloc(n + 1, 2);
    int w = 0;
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
    String *s = new_string(wide, w);
    free(wide);
    free(text);
    return s;
}
int32_t J_java_io_Host_stdin(Obj *into, int32_t off, int32_t len) {
    if (!within(into, off, len)) return -1;
    int n;
    while ((n = host_stdin(bytes_of(into) + off, len)) == -2) pause_for(5);
    return n;
}
int32_t J_java_net_Host_connect(String *host, int32_t port) { return host_net_connect(utf8(host), port); }
int32_t J_java_net_Host_listen(int32_t port) { return host_net_listen(port); }
int32_t J_java_net_Host_accept(int32_t fd) { return host_net_accept(fd); }
int32_t J_java_net_Host_receive(int32_t fd, Obj *into, int32_t off, int32_t len) {
    return within(into, off, len) ? host_net_receive(fd, bytes_of(into) + off, len) : -3;
}
int32_t J_java_net_Host_send(int32_t fd, Obj *from, int32_t off, int32_t len) {
    return within(from, off, len) ? host_net_send(fd, bytes_of(from) + off, len) : -3;
}
void J_java_net_Host_close(int32_t fd) { host_net_close(fd); }
int32_t J_java_time_ZoneId_offset(String *zone, int64_t second) {
    const char *name = utf8(zone);
    int n = 0;
    while (name[n]) n++;
    return host_zone_offset(name, n, (double)second);
}
String *J_java_time_ZoneId_systemName(void) {
    char name[128];
    int n = host_zone_name((uint8_t *)name, sizeof name - 1);
    name[n] = 0;
    return new_ascii(name);
}
void J_java_awt_Toolkit_clipboardPut(String *s) {
    if (s) host_clipboard_put(chars(s), s->value->length);
}
String *J_java_awt_Toolkit_clipboardGet(void) {
    int n = host_clipboard_get(0, 0);
    if (n < 0) return 0;
    uint16_t *text = malloc((size_t)n * 2 + 2);
    n = host_clipboard_get(text, n);
    String *s = new_string(text, n < 0 ? 0 : n);
    free(text);
    return s;
}
Obj *J_java_net_Host_fetch(String *url) {
    int request = -1;
    /* The others run while it is on its way. */
    AWAY(request = host_fetch(utf8(url)));
    if (request < 0) return 0;
    Obj *a = jrt_new_array(find_class("[B"), host_fetched(request, 0));
    host_fetched(request, bytes_of(a));
    return a;
}

#ifdef JRT_JNI
#include "jni.c"
#else
/* Without native methods there is nothing for a library to do. */
void J_java_lang_System_load(String *path) {}
void J_java_lang_System_loadLibrary(String *name) {}
#endif

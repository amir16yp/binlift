#include <jni.h>

JNIEXPORT jint JNICALL Java_Natives_add(JNIEnv *env, jclass k, jint a, jint b) { return a + b; }
JNIEXPORT jlong JNICALL Java_Natives_mix(JNIEnv *env, jclass k, jbyte a, jshort b, jchar c, jlong d, jfloat e, jdouble f, jboolean g) {
    return a + b + c + d + (jlong)(e * 4) + (jlong)(f * 4) + g;
}
JNIEXPORT jboolean JNICALL Java_Natives_odd(JNIEnv *env, jclass k, jint x) { return x & 1; }
JNIEXPORT jchar JNICALL Java_Natives_next(JNIEnv *env, jclass k, jchar c) { return (jchar)(c + 1); }
JNIEXPORT jstring JNICALL Java_Natives_shout(JNIEnv *env, jobject self, jstring s) {
    const char *in = (*env)->GetStringUTFChars(env, s, 0);
    char out[256];
    int i = 0;
    for (; in[i] && i < 255; i++) out[i] = in[i] >= 'a' && in[i] <= 'z' ? (char)(in[i] - 32) : in[i];
    out[i] = 0;
    (*env)->ReleaseStringUTFChars(env, s, in);
    return (*env)->NewStringUTF(env, out);
}
JNIEXPORT void JNICALL Java_Natives_bump(JNIEnv *env, jobject self, jint by) {
    jfieldID f = (*env)->GetFieldID(env, (*env)->GetObjectClass(env, self), "counter", "I");
    (*env)->SetIntField(env, self, f, (*env)->GetIntField(env, self, f) + by);
}
JNIEXPORT jint JNICALL Java_Natives_sum(JNIEnv *env, jclass k, jintArray a) {
    jsize n = (*env)->GetArrayLength(env, a);
    jint *v = (*env)->GetIntArrayElements(env, a, 0), total = 0;
    for (int i = 0; i < n; i++) total += v[i];
    (*env)->ReleaseIntArrayElements(env, a, v, JNI_ABORT);
    return total;
}
JNIEXPORT jdoubleArray JNICALL Java_Natives_squares(JNIEnv *env, jclass k, jint n) {
    jdoubleArray a = (*env)->NewDoubleArray(env, n);
    for (int i = 0; i < n; i++) {
        jdouble v = i * i;
        (*env)->SetDoubleArrayRegion(env, a, i, 1, &v);
    }
    return a;
}
JNIEXPORT jobjectArray JNICALL Java_Natives_words(JNIEnv *env, jclass k, jstring text) {
    const jchar *c = (*env)->GetStringChars(env, text, 0);
    jsize n = (*env)->GetStringLength(env, text), count = 0, from = 0;
    jobjectArray out = (*env)->NewObjectArray(env, 3, (*env)->FindClass(env, "java/lang/String"), 0);
    for (jsize i = 0; i <= n; i++)
        if (i == n || c[i] == ' ') {
            (*env)->SetObjectArrayElement(env, out, count++, (*env)->NewString(env, c + from, i - from));
            from = i + 1;
        }
    return out;
}
JNIEXPORT jstring JNICALL Java_Natives_callBack(JNIEnv *env, jclass k, jobject self) {
    jmethodID describe = (*env)->GetMethodID(env, k, "describe", "(I)Ljava/lang/String;");
    jmethodID triple = (*env)->GetStaticMethodID(env, k, "triple", "(I)I");
    jfieldID greeting = (*env)->GetStaticFieldID(env, k, "greeting", "Ljava/lang/String;");
    jint n = (*env)->CallStaticIntMethod(env, k, triple, 14);
    jstring s = (jstring)(*env)->CallObjectMethod(env, self, describe, n);
    (*env)->SetStaticObjectField(env, k, greeting, (*env)->NewStringUTF(env, "changed in C"));
    return s;
}
JNIEXPORT jobject JNICALL Java_Natives_make(JNIEnv *env, jclass k, jint x, jstring y) {
    jclass pair = (*env)->FindClass(env, "Natives$Pair");
    jmethodID init = (*env)->GetMethodID(env, pair, "<init>", "(ILjava/lang/String;)V");
    return (*env)->NewObject(env, pair, init, x, y);
}
JNIEXPORT void JNICALL Java_Natives_raise(JNIEnv *env, jclass k, jstring message) {
    const char *m = (*env)->GetStringUTFChars(env, message, 0);
    (*env)->ThrowNew(env, (*env)->FindClass(env, "java/lang/IllegalArgumentException"), m);
    (*env)->ReleaseStringUTFChars(env, message, m);
}
/* Enough garbage that the collector runs while this holds references. */
JNIEXPORT jint JNICALL Java_Natives_churn(JNIEnv *env, jclass k, jint rounds) {
    jmethodID build = (*env)->GetStaticMethodID(env, k, "build", "(I)Ljava/lang/String;");
    jstring first = (jstring)(*env)->CallStaticObjectMethod(env, k, build, 123);
    for (int i = 0; i < rounds; i++) {
        jstring s = (jstring)(*env)->CallStaticObjectMethod(env, k, build, i);
        (*env)->DeleteLocalRef(env, s);
    }
    return (*env)->GetStringLength(env, first);
}
static jint JNICALL twice(JNIEnv *env, jclass k, jint x) { return 2 * x; }
JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    JNIEnv *env;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_8) != JNI_OK) return -1;
    JNINativeMethod m = {"registered", "(I)I", (void *)twice};
    (*env)->RegisterNatives(env, (*env)->FindClass(env, "Natives"), &m, 1);
    return JNI_VERSION_1_8;
}
/* Methods of the JDK's own classes. */
JNIEXPORT jstring JNICALL Java_Natives_jdk(JNIEnv *env, jclass k, jstring word) {
    jclass list = (*env)->FindClass(env, "java/util/ArrayList");
    jobject all = (*env)->NewObject(env, list, (*env)->GetMethodID(env, list, "<init>", "()V"));
    jmethodID add = (*env)->GetMethodID(env, list, "add", "(Ljava/lang/Object;)Z");
    jclass string = (*env)->GetObjectClass(env, word);
    jmethodID upper = (*env)->GetMethodID(env, string, "toUpperCase", "()Ljava/lang/String;");
    jmethodID part = (*env)->GetMethodID(env, string, "substring", "(II)Ljava/lang/String;");
    (*env)->CallBooleanMethod(env, all, add, (*env)->CallObjectMethod(env, word, upper));
    (*env)->CallBooleanMethod(env, all, add, (*env)->CallObjectMethod(env, word, part, 0, 4));
    jclass math = (*env)->FindClass(env, "java/lang/Math");
    jint most = (*env)->CallStaticIntMethod(env, math, (*env)->GetStaticMethodID(env, math, "max", "(II)I"),
                                            (*env)->CallIntMethod(env, all, (*env)->GetMethodID(env, list, "size", "()I")), 1);
    (*env)->CallBooleanMethod(env, all, add, (*env)->CallStaticObjectMethod(env, string,
        (*env)->GetStaticMethodID(env, string, "valueOf", "(I)Ljava/lang/String;"), most));
    return (jstring)(*env)->CallObjectMethod(env, all, (*env)->GetMethodID(env, list, "toString", "()Ljava/lang/String;"));
}

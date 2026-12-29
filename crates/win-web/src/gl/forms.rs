//! The functions of OpenGL that are others with their numbers in another type,
//! and the last few that only set something.

use super::*;

/// A number of the program, as it is or as the part of 1 that it stands for.
pub trait Number: Copy {
    fn real(self) -> f32;
    fn part(self) -> f32;
}
macro_rules! number {
    ($($t:ty: $v:ident => $part:expr;)*) => {$(
        impl Number for $t {
            fn real(self) -> f32 {
                self as f32
            }
            fn part(self) -> f32 {
                let $v = self;
                $part
            }
        }
    )*};
}
number! {
    i8: v => (2.0 * v as f32 + 1.0) / 255.0;
    i16: v => (2.0 * v as f32 + 1.0) / 65535.0;
    i32: v => ((2.0 * v as f64 + 1.0) / 4294967295.0) as f32;
    u8: v => v as f32 / 255.0;
    u16: v => v as f32 / 65535.0;
    u32: v => (v as f64 / 4294967295.0) as f32;
    f32: v => v;
    f64: v => v as f32;
}

/// Numbers of the program's as parts of 1.
pub fn parts<T: Number, const N: usize>(at: u32) -> [f32; N] {
    std::array::from_fn(|i| read::<T>(at + (i * std::mem::size_of::<T>()) as u32).part())
}
pub fn reals<T: Number, const N: usize>(at: u32) -> [f32; N] {
    std::array::from_fn(|i| read::<T>(at + (i * std::mem::size_of::<T>()) as u32).real())
}

/// A function whose arguments become an array for another, and the one that
/// reads them instead.
macro_rules! forms {
    ($($one:ident $many:ident ($($v:ident)*: $t:ty) $how:ident => $f:expr;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $one($($v: $t),*) {
            $f([$($v.$how()),*]);
        }
        #[no_mangle]
        pub extern "C" fn $many(at: u32) {
            let [$($v),*] = read(at);
            $one($($v),*);
        }
    )*};
}
/// The same with the unit before them.
macro_rules! units {
    ($($one:ident $many:ident ($($v:ident)*: $t:ty);)*) => {$(
        #[no_mangle]
        pub extern "C" fn $one(n: u32, $($v: $t),*) {
            unit_coordinate(n, whole([$($v.real()),*]));
        }
        #[no_mangle]
        pub extern "C" fn $many(n: u32, at: u32) {
            let [$($v),*] = read(at);
            $one(n, $($v),*);
        }
    )*};
}

/// Four numbers from fewer.
fn whole<const N: usize>(v: [f32; N]) -> [f32; 4] {
    std::array::from_fn(|i| v.get(i).copied().unwrap_or((i == 3) as u8 as f32))
}
fn color<const N: usize>(v: [f32; N]) {
    let [r, g, b, a] = whole(v);
    x_glColor4f(r, g, b, a);
}
fn normal([x, y, z]: [f32; 3]) {
    x_glNormal3f(x, y, z);
}
fn coordinate<const N: usize>(v: [f32; N]) {
    let [s, t, r, q] = whole(v);
    x_glTexCoord4f(s, t, r, q);
}
fn unit_coordinate(n: u32, v: [f32; 4]) {
    lists::record(move || {
        if let Some(uv) = gl().now.uv.get_mut(n.wrapping_sub(0x84c0) as usize) {
            *uv = v;
        }
    });
}
fn corner<const N: usize>(v: [f32; N]) {
    let [x, y, z, w] = whole(v);
    x_glVertex4f(x, y, z, w);
}
fn place<const N: usize>(v: [f32; N]) {
    raster::put_raster(whole(v));
}
fn index([v]: [f32; 1]) {
    lists::record(move || gl().index = v);
}
//= void glColor3b(s8, s8, s8)
//= void glColor3bv(ptr)
//= void glColor3d(double, double, double)
//= void glColor3dv(ptr)
//= void glColor3i(i32, i32, i32)
//= void glColor3iv(ptr)
//= void glColor3s(s16, s16, s16)
//= void glColor3sv(ptr)
//= void glColor3ui(i32, i32, i32)
//= void glColor3uiv(ptr)
//= void glColor3us(i16, i16, i16)
//= void glColor3usv(ptr)
//= void glColor4b(s8, s8, s8, s8)
//= void glColor4bv(ptr)
//= void glColor4d(double, double, double, double)
//= void glColor4dv(ptr)
//= void glColor4i(i32, i32, i32, i32)
//= void glColor4iv(ptr)
//= void glColor4s(s16, s16, s16, s16)
//= void glColor4sv(ptr)
//= void glColor4ui(i32, i32, i32, i32)
//= void glColor4uiv(ptr)
//= void glColor4us(i16, i16, i16, i16)
//= void glColor4usv(ptr)
//= void glNormal3b(s8, s8, s8)
//= void glNormal3bv(ptr)
//= void glNormal3d(double, double, double)
//= void glNormal3dv(ptr)
//= void glNormal3i(i32, i32, i32)
//= void glNormal3iv(ptr)
//= void glNormal3s(s16, s16, s16)
//= void glNormal3sv(ptr)
//= void glTexCoord1d(double)
//= void glTexCoord1dv(ptr)
//= void glTexCoord1f(float)
//= void glTexCoord1fv(ptr)
//= void glTexCoord1i(i32)
//= void glTexCoord1iv(ptr)
//= void glTexCoord1s(s16)
//= void glTexCoord1sv(ptr)
//= void glTexCoord2d(double, double)
//= void glTexCoord2dv(ptr)
//= void glTexCoord2i(i32, i32)
//= void glTexCoord2iv(ptr)
//= void glTexCoord2s(s16, s16)
//= void glTexCoord2sv(ptr)
//= void glTexCoord3d(double, double, double)
//= void glTexCoord3dv(ptr)
//= void glTexCoord3fv(ptr)
//= void glTexCoord3i(i32, i32, i32)
//= void glTexCoord3iv(ptr)
//= void glTexCoord3s(s16, s16, s16)
//= void glTexCoord3sv(ptr)
//= void glTexCoord4d(double, double, double, double)
//= void glTexCoord4dv(ptr)
//= void glTexCoord4fv(ptr)
//= void glTexCoord4i(i32, i32, i32, i32)
//= void glTexCoord4iv(ptr)
//= void glTexCoord4s(s16, s16, s16, s16)
//= void glTexCoord4sv(ptr)
//= void glVertex2dv(ptr)
//= void glVertex2iv(ptr)
//= void glVertex2s(s16, s16)
//= void glVertex2sv(ptr)
//= void glVertex3dv(ptr)
//= void glVertex3i(i32, i32, i32)
//= void glVertex3iv(ptr)
//= void glVertex3s(s16, s16, s16)
//= void glVertex3sv(ptr)
//= void glVertex4d(double, double, double, double)
//= void glVertex4dv(ptr)
//= void glVertex4fv(ptr)
//= void glVertex4i(i32, i32, i32, i32)
//= void glVertex4iv(ptr)
//= void glVertex4s(s16, s16, s16, s16)
//= void glVertex4sv(ptr)
//= void glRasterPos2d(double, double)
//= void glRasterPos2dv(ptr)
//= void glRasterPos2f(float, float)
//= void glRasterPos2fv(ptr)
//= void glRasterPos2i(i32, i32)
//= void glRasterPos2iv(ptr)
//= void glRasterPos2s(s16, s16)
//= void glRasterPos2sv(ptr)
//= void glRasterPos3d(double, double, double)
//= void glRasterPos3dv(ptr)
//= void glRasterPos3f(float, float, float)
//= void glRasterPos3fv(ptr)
//= void glRasterPos3i(i32, i32, i32)
//= void glRasterPos3iv(ptr)
//= void glRasterPos3s(s16, s16, s16)
//= void glRasterPos3sv(ptr)
//= void glRasterPos4d(double, double, double, double)
//= void glRasterPos4dv(ptr)
//= void glRasterPos4f(float, float, float, float)
//= void glRasterPos4fv(ptr)
//= void glRasterPos4i(i32, i32, i32, i32)
//= void glRasterPos4iv(ptr)
//= void glRasterPos4s(s16, s16, s16, s16)
//= void glRasterPos4sv(ptr)
//= void glIndexd(double)
//= void glIndexdv(ptr)
//= void glIndexf(float)
//= void glIndexfv(ptr)
//= void glIndexi(i32)
//= void glIndexiv(ptr)
//= void glIndexs(s16)
//= void glIndexsv(ptr)
//= void glIndexub(i8)
//= void glIndexubv(ptr)
forms! {
    x_glColor3b x_glColor3bv (x y z: i8) part => color;
    x_glColor3d x_glColor3dv (x y z: f64) part => color;
    x_glColor3i x_glColor3iv (x y z: i32) part => color;
    x_glColor3s x_glColor3sv (x y z: i16) part => color;
    x_glColor3ui x_glColor3uiv (x y z: u32) part => color;
    x_glColor3us x_glColor3usv (x y z: u16) part => color;
    x_glColor4b x_glColor4bv (x y z w: i8) part => color;
    x_glColor4d x_glColor4dv (x y z w: f64) part => color;
    x_glColor4i x_glColor4iv (x y z w: i32) part => color;
    x_glColor4s x_glColor4sv (x y z w: i16) part => color;
    x_glColor4ui x_glColor4uiv (x y z w: u32) part => color;
    x_glColor4us x_glColor4usv (x y z w: u16) part => color;
    x_glNormal3b x_glNormal3bv (x y z: i8) part => normal;
    x_glNormal3d x_glNormal3dv (x y z: f64) part => normal;
    x_glNormal3i x_glNormal3iv (x y z: i32) part => normal;
    x_glNormal3s x_glNormal3sv (x y z: i16) part => normal;
    x_glTexCoord1d x_glTexCoord1dv (x: f64) real => coordinate;
    x_glTexCoord1f x_glTexCoord1fv (x: f32) real => coordinate;
    x_glTexCoord1i x_glTexCoord1iv (x: i32) real => coordinate;
    x_glTexCoord1s x_glTexCoord1sv (x: i16) real => coordinate;
    x_glTexCoord2d x_glTexCoord2dv (x y: f64) real => coordinate;
    x_glTexCoord2i x_glTexCoord2iv (x y: i32) real => coordinate;
    x_glTexCoord2s x_glTexCoord2sv (x y: i16) real => coordinate;
    x_glTexCoord3d x_glTexCoord3dv (x y z: f64) real => coordinate;
    x_glTexCoord3i x_glTexCoord3iv (x y z: i32) real => coordinate;
    x_glTexCoord3s x_glTexCoord3sv (x y z: i16) real => coordinate;
    x_glTexCoord4d x_glTexCoord4dv (x y z w: f64) real => coordinate;
    x_glTexCoord4i x_glTexCoord4iv (x y z w: i32) real => coordinate;
    x_glTexCoord4s x_glTexCoord4sv (x y z w: i16) real => coordinate;
    x_glVertex2s x_glVertex2sv (x y: i16) real => corner;
    x_glVertex3i x_glVertex3iv (x y z: i32) real => corner;
    x_glVertex3s x_glVertex3sv (x y z: i16) real => corner;
    x_glVertex4d x_glVertex4dv (x y z w: f64) real => corner;
    x_glVertex4i x_glVertex4iv (x y z w: i32) real => corner;
    x_glVertex4s x_glVertex4sv (x y z w: i16) real => corner;
    x_glRasterPos2d x_glRasterPos2dv (x y: f64) real => place;
    x_glRasterPos2f x_glRasterPos2fv (x y: f32) real => place;
    x_glRasterPos2i x_glRasterPos2iv (x y: i32) real => place;
    x_glRasterPos2s x_glRasterPos2sv (x y: i16) real => place;
    x_glRasterPos3d x_glRasterPos3dv (x y z: f64) real => place;
    x_glRasterPos3f x_glRasterPos3fv (x y z: f32) real => place;
    x_glRasterPos3i x_glRasterPos3iv (x y z: i32) real => place;
    x_glRasterPos3s x_glRasterPos3sv (x y z: i16) real => place;
    x_glRasterPos4d x_glRasterPos4dv (x y z w: f64) real => place;
    x_glRasterPos4f x_glRasterPos4fv (x y z w: f32) real => place;
    x_glRasterPos4i x_glRasterPos4iv (x y z w: i32) real => place;
    x_glRasterPos4s x_glRasterPos4sv (x y z w: i16) real => place;
    x_glIndexd x_glIndexdv (x: f64) real => index;
    x_glIndexf x_glIndexfv (x: f32) real => index;
    x_glIndexi x_glIndexiv (x: i32) real => index;
    x_glIndexs x_glIndexsv (x: i16) real => index;
    x_glIndexub x_glIndexubv (x: u8) real => index;
}
#[no_mangle]
pub extern "C" fn x_glTexCoord3fv(at: u32) {
    let [x, y, z]: [f32; 3] = read(at);
    x_glTexCoord3f(x, y, z);
}
#[no_mangle]
pub extern "C" fn x_glTexCoord4fv(at: u32) {
    let [x, y, z, w]: [f32; 4] = read(at);
    x_glTexCoord4f(x, y, z, w);
}
#[no_mangle]
pub extern "C" fn x_glVertex2dv(at: u32) {
    let [x, y]: [f64; 2] = read(at);
    x_glVertex2d(x, y);
}
#[no_mangle]
pub extern "C" fn x_glVertex2iv(at: u32) {
    let [x, y]: [i32; 2] = read(at);
    x_glVertex2i(x, y);
}
#[no_mangle]
pub extern "C" fn x_glVertex3dv(at: u32) {
    let [x, y, z]: [f64; 3] = read(at);
    x_glVertex3d(x, y, z);
}
#[no_mangle]
pub extern "C" fn x_glVertex4fv(at: u32) {
    let [x, y, z, w]: [f32; 4] = read(at);
    x_glVertex4f(x, y, z, w);
}
//= void glMultiTexCoord1d|glMultiTexCoord1dARB(i32, double) = x_glMultiTexCoord1d
//= void glMultiTexCoord1dv|glMultiTexCoord1dvARB(i32, ptr) = x_glMultiTexCoord1dv
//= void glMultiTexCoord1f|glMultiTexCoord1fARB(i32, float) = x_glMultiTexCoord1f
//= void glMultiTexCoord1fv|glMultiTexCoord1fvARB(i32, ptr) = x_glMultiTexCoord1fv
//= void glMultiTexCoord1i|glMultiTexCoord1iARB(i32, i32) = x_glMultiTexCoord1i
//= void glMultiTexCoord1iv|glMultiTexCoord1ivARB(i32, ptr) = x_glMultiTexCoord1iv
//= void glMultiTexCoord1s|glMultiTexCoord1sARB(i32, s16) = x_glMultiTexCoord1s
//= void glMultiTexCoord1sv|glMultiTexCoord1svARB(i32, ptr) = x_glMultiTexCoord1sv
//= void glMultiTexCoord2d|glMultiTexCoord2dARB(i32, double, double) = x_glMultiTexCoord2d
//= void glMultiTexCoord2dv|glMultiTexCoord2dvARB(i32, ptr) = x_glMultiTexCoord2dv
//= void glMultiTexCoord2fv|glMultiTexCoord2fvARB(i32, ptr) = x_glMultiTexCoord2fv
//= void glMultiTexCoord2i|glMultiTexCoord2iARB(i32, i32, i32) = x_glMultiTexCoord2i
//= void glMultiTexCoord2iv|glMultiTexCoord2ivARB(i32, ptr) = x_glMultiTexCoord2iv
//= void glMultiTexCoord2s|glMultiTexCoord2sARB(i32, s16, s16) = x_glMultiTexCoord2s
//= void glMultiTexCoord2sv|glMultiTexCoord2svARB(i32, ptr) = x_glMultiTexCoord2sv
//= void glMultiTexCoord3d|glMultiTexCoord3dARB(i32, double, double, double) = x_glMultiTexCoord3d
//= void glMultiTexCoord3dv|glMultiTexCoord3dvARB(i32, ptr) = x_glMultiTexCoord3dv
//= void glMultiTexCoord3f|glMultiTexCoord3fARB(i32, float, float, float) = x_glMultiTexCoord3f
//= void glMultiTexCoord3fv|glMultiTexCoord3fvARB(i32, ptr) = x_glMultiTexCoord3fv
//= void glMultiTexCoord3i|glMultiTexCoord3iARB(i32, i32, i32, i32) = x_glMultiTexCoord3i
//= void glMultiTexCoord3iv|glMultiTexCoord3ivARB(i32, ptr) = x_glMultiTexCoord3iv
//= void glMultiTexCoord3s|glMultiTexCoord3sARB(i32, s16, s16, s16) = x_glMultiTexCoord3s
//= void glMultiTexCoord3sv|glMultiTexCoord3svARB(i32, ptr) = x_glMultiTexCoord3sv
//= void glMultiTexCoord4d|glMultiTexCoord4dARB(i32, double, double, double, double) = x_glMultiTexCoord4d
//= void glMultiTexCoord4dv|glMultiTexCoord4dvARB(i32, ptr) = x_glMultiTexCoord4dv
//= void glMultiTexCoord4f|glMultiTexCoord4fARB(i32, float, float, float, float) = x_glMultiTexCoord4f
//= void glMultiTexCoord4fv|glMultiTexCoord4fvARB(i32, ptr) = x_glMultiTexCoord4fv
//= void glMultiTexCoord4i|glMultiTexCoord4iARB(i32, i32, i32, i32, i32) = x_glMultiTexCoord4i
//= void glMultiTexCoord4iv|glMultiTexCoord4ivARB(i32, ptr) = x_glMultiTexCoord4iv
//= void glMultiTexCoord4s|glMultiTexCoord4sARB(i32, s16, s16, s16, s16) = x_glMultiTexCoord4s
//= void glMultiTexCoord4sv|glMultiTexCoord4svARB(i32, ptr) = x_glMultiTexCoord4sv
units! {
    x_glMultiTexCoord1d x_glMultiTexCoord1dv (x: f64);
    x_glMultiTexCoord1f x_glMultiTexCoord1fv (x: f32);
    x_glMultiTexCoord1i x_glMultiTexCoord1iv (x: i32);
    x_glMultiTexCoord1s x_glMultiTexCoord1sv (x: i16);
    x_glMultiTexCoord2d x_glMultiTexCoord2dv (x y: f64);
    x_glMultiTexCoord2i x_glMultiTexCoord2iv (x y: i32);
    x_glMultiTexCoord2s x_glMultiTexCoord2sv (x y: i16);
    x_glMultiTexCoord3d x_glMultiTexCoord3dv (x y z: f64);
    x_glMultiTexCoord3f x_glMultiTexCoord3fv (x y z: f32);
    x_glMultiTexCoord3i x_glMultiTexCoord3iv (x y z: i32);
    x_glMultiTexCoord3s x_glMultiTexCoord3sv (x y z: i16);
    x_glMultiTexCoord4d x_glMultiTexCoord4dv (x y z w: f64);
    x_glMultiTexCoord4f x_glMultiTexCoord4fv (x y z w: f32);
    x_glMultiTexCoord4i x_glMultiTexCoord4iv (x y z w: i32);
    x_glMultiTexCoord4s x_glMultiTexCoord4sv (x y z w: i16);
}
#[no_mangle]
pub extern "C" fn x_glMultiTexCoord2fv(n: u32, at: u32) {
    x_glMultiTexCoord2f(n, read(at), read(at + 4));
}

macro_rules! rectangles {
    ($($one:ident $many:ident $t:ty;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $one(x0: $t, y0: $t, x1: $t, y1: $t) {
            x_glRectf(x0 as f32, y0 as f32, x1 as f32, y1 as f32);
        }
        #[no_mangle]
        pub extern "C" fn $many(first: u32, second: u32) {
            let ([x0, y0], [x1, y1]): ([$t; 2], [$t; 2]) = (read(first), read(second));
            $one(x0, y0, x1, y1);
        }
    )*};
}
//= void glRectd(double, double, double, double)
//= void glRectdv(ptr, ptr)
//= void glRecti(i32, i32, i32, i32)
//= void glRectiv(ptr, ptr)
//= void glRects(s16, s16, s16, s16)
//= void glRectsv(ptr, ptr)
rectangles! {
    x_glRectd x_glRectdv f64;
    x_glRecti x_glRectiv i32;
    x_glRects x_glRectsv i16;
}
//= void glRectfv(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_glRectfv(first: u32, second: u32) {
    let ([x0, y0], [x1, y1]): ([f32; 2], [f32; 2]) = (read(first), read(second));
    x_glRectf(x0, y0, x1, y1);
}

//= void glEdgeFlag(i8)
#[no_mangle]
pub extern "C" fn x_glEdgeFlag(on: u8) {
    lists::record(move || gl().now.edge = on != 0);
}
//= void glEdgeFlagv(ptr)
#[no_mangle]
pub extern "C" fn x_glEdgeFlagv(at: u32) {
    x_glEdgeFlag(read(at));
}

// ---- Parameters as whole numbers: colors are parts of 1, others as they are -------------------------

/// Four whole numbers, or one for all.
fn four(at: u32, color: bool, many: bool) -> [f32; 4] {
    if color {
        parts::<i32, 4>(at)
    } else if many {
        reals::<i32, 4>(at)
    } else {
        [read::<i32>(at) as f32; 4]
    }
}
//= void glFogiv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glFogiv(what: u32, at: u32) {
    let v = four(at, what == 0xb66, false);
    lists::record(move || fog(what, v));
}
//= void glLightiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glLightiv(n: u32, what: u32, at: u32) {
    let v = if what == 0x1204 {
        let [x, y, z] = reals::<i32, 3>(at);
        [x, y, z, 0.0]
    } else {
        four(at, what < 0x1203, what == 0x1203)
    };
    lists::record(move || light(n, what, v));
}
//= void glLightModeliv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glLightModeliv(what: u32, at: u32) {
    let v = four(at, what == 0xb53, false);
    lists::record(move || light_model(what, v));
}
//= void glMaterialiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glMaterialiv(face: u32, what: u32, at: u32) {
    let v = match what {
        0x1603 => {
            let [a, b, c] = reals::<i32, 3>(at);
            [a, b, c, 0.0]
        }
        _ => four(at, what != 0x1601, false),
    };
    lists::record(move || material(face, what, v));
}
//= void glMateriali(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glMateriali(face: u32, what: u32, v: i32) {
    x_glMaterialf(face, what, v as f32);
}
//= void glTexEnviv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexEnviv(target: u32, what: u32, at: u32) {
    let v = four(at, what == 0x2201, false);
    lists::record(move || environment(target, what, v));
}
//= void glTexGeniv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexGeniv(coordinate: u32, what: u32, at: u32) {
    let v = four(at, false, what != 0x2500);
    lists::record(move || generator(coordinate, what, v));
}
//= void glTexGendv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexGendv(coordinate: u32, what: u32, at: u32) {
    let v = if what == 0x2500 { [read::<f64>(at) as f32; 4] } else { reals::<f64, 4>(at) };
    lists::record(move || generator(coordinate, what, v));
}
//= void glTexGend(i32, i32, double)
#[no_mangle]
pub extern "C" fn x_glTexGend(coordinate: u32, what: u32, v: f64) {
    x_glTexGenf(coordinate, what, v as f32);
}

// ---- Matrices whose rows come first ------------------------------------------------------------------

fn across(m: Matrix) -> Matrix {
    std::array::from_fn(|i| m[i / 4 + i % 4 * 4])
}
//= void glLoadTransposeMatrixf|glLoadTransposeMatrixfARB(ptr) = x_glLoadTransposeMatrixf
#[no_mangle]
pub extern "C" fn x_glLoadTransposeMatrixf(at: u32) {
    let m = across(floats(at));
    lists::record(move || *top(gl().mode) = m);
}
//= void glLoadTransposeMatrixd|glLoadTransposeMatrixdARB(ptr) = x_glLoadTransposeMatrixd
#[no_mangle]
pub extern "C" fn x_glLoadTransposeMatrixd(at: u32) {
    let m = across(read::<[f64; 16]>(at).map(|v| v as f32));
    lists::record(move || *top(gl().mode) = m);
}
//= void glMultTransposeMatrixf|glMultTransposeMatrixfARB(ptr) = x_glMultTransposeMatrixf
#[no_mangle]
pub extern "C" fn x_glMultTransposeMatrixf(at: u32) {
    let m = across(floats(at));
    lists::record(move || multiply(m));
}
//= void glMultTransposeMatrixd|glMultTransposeMatrixdARB(ptr) = x_glMultTransposeMatrixd
#[no_mangle]
pub extern "C" fn x_glMultTransposeMatrixd(at: u32) {
    let m = across(read::<[f64; 16]>(at).map(|v| v as f32));
    lists::record(move || multiply(m));
}
//= void glSampleCoverage|glSampleCoverageARB(float, i8) = x_glSampleCoverage
#[no_mangle]
pub extern "C" fn x_glSampleCoverage(v: f32, inverted: u8) {
    // There is one sample a pixel, so that this is only kept.
    lists::record(move || set().coverage = (v.clamp(0.0, 1.0), inverted != 0));
}

// ---- The program's side --------------------------------------------------------------------------------

/// What `glPushClientAttrib` keeps: how pixels lie, and the arrays.
type Kept = (u32, [pixels::Store; 2], [Array; 5], [Array; UNITS], usize, buffers::Client);
fn kept() -> &'static mut Vec<Kept> {
    global!(KEPT: Vec<Kept> = Vec::new())
}
pub fn reset() {
    kept().clear();
}
pub fn depth() -> usize {
    kept().len()
}
//= void glPushClientAttrib(i32)
#[no_mangle]
pub extern "C" fn x_glPushClientAttrib(which: u32) {
    let g = gl();
    if kept().len() >= 16 {
        return wrong(OVERFLOW);
    }
    kept().push((which, [g.unpack, g.pack], [g.position, g.normal, g.color, g.edge, g.indices], g.uv, g.client, buffers::kept()));
}
//= void glPopClientAttrib()
#[no_mangle]
pub extern "C" fn x_glPopClientAttrib() {
    let g = gl();
    let Some((which, stores, arrays, uv, client, more)) = kept().pop() else { return wrong(UNDERFLOW) };
    if which & 1 != 0 {
        [g.unpack, g.pack] = stores;
    }
    if which & 2 != 0 {
        [g.position, g.normal, g.color, g.edge, g.indices] = arrays;
        (g.uv, g.client) = (uv, client);
        buffers::restore(more);
    }
}

//= void glInterleavedArrays(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glInterleavedArrays(format: u32, stride: u32, at: u32) {
    const BYTES: u32 = 0x1401;
    const REAL: u32 = 0x1406;
    // How many numbers of coordinates, of a color and of a place there are, the
    // color's type, and where the color, the normal and the place are.
    let (uv, color, corner, kind, color_at, normal_at, corner_at, size) = match format {
        0x2a20 => (0, 0, 2, REAL, 0, None, 0, 8),
        0x2a21 => (0, 0, 3, REAL, 0, None, 0, 12),
        0x2a22 => (0, 4, 2, BYTES, 0, None, 4, 12),
        0x2a23 => (0, 4, 3, BYTES, 0, None, 4, 16),
        0x2a24 => (0, 3, 3, REAL, 0, None, 12, 24),
        0x2a25 => (0, 0, 3, REAL, 0, Some(0), 12, 24),
        0x2a26 => (0, 4, 3, REAL, 0, Some(16), 28, 40),
        0x2a27 => (2, 0, 3, REAL, 0, None, 8, 20),
        0x2a28 => (4, 0, 4, REAL, 0, None, 16, 32),
        0x2a29 => (2, 4, 3, BYTES, 8, None, 12, 24),
        0x2a2a => (2, 3, 3, REAL, 8, None, 20, 32),
        0x2a2b => (2, 0, 3, REAL, 0, Some(8), 20, 32),
        0x2a2c => (2, 4, 3, REAL, 8, Some(24), 36, 48),
        0x2a2d => (4, 4, 4, REAL, 16, Some(32), 44, 60),
        _ => return wrong(INVALID_ENUM),
    };
    let stride = if stride == 0 { size } else { stride };
    let g = gl();
    (g.edge.on, g.indices.on) = (false, false);
    let put = |a: &mut Array, count: u32, kind: u32, from: u32| {
        a.on = count != 0;
        if a.on {
            array(a, count, kind, stride, at + from);
        }
    };
    put(&mut g.uv[g.client], uv, REAL, 0);
    put(&mut g.color, color, kind, color_at);
    put(&mut g.normal, if normal_at.is_some() { 3 } else { 0 }, REAL, normal_at.unwrap_or(0));
    put(&mut g.position, corner, REAL, corner_at);
}

// ---- Layers of windows, of which there is only the main one --------------------------------------------

//= i32 wglDescribeLayerPlane(i32, i32, i32, i32, ptr) => 0
//= i32 wglGetLayerPaletteEntries(i32, i32, i32, i32, ptr) => 0
//= i32 wglSetLayerPaletteEntries(i32, i32, i32, i32, ptr) => 0
//= i32 wglRealizeLayerPalette(i32, i32, i32) => 0
//= i32 wglSwapLayerBuffers(i32, i32)
#[no_mangle]
pub extern "C" fn x_wglSwapLayerBuffers(dc: u32, planes: u32) -> i32 {
    if planes & 1 != 0 {
        x_SwapBuffers(dc)
    } else {
        0
    }
}

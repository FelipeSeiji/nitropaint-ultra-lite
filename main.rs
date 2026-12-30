#![no_std]
#![no_main]
#![allow(non_snake_case, static_mut_refs)]
use core::{ffi::CStr, mem::*, ptr::*};
type P = *mut u8;
type U = usize;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { _exit(101) }
}
#[no_mangle]
pub extern "C" fn rust_eh_personality() {}
#[link(name = "c")]
extern "C" {
    fn _exit(n: i32) -> !;
    fn malloc(n: U) -> P;
    fn free(p: P);
    fn mmap(p: P, n: U, prot: i32, flags: i32, fd: i32, offset: U) -> P;
    fn munmap(p: P, n: U) -> i32;
    fn madvise(p: P, n: U, a: i32) -> i32;
    fn snprintf(p: P, n: U, fmt: *const u8, ...) -> i32;
    fn sscanf(p: *const u8, fmt: *const u8, ...) -> i32;
    fn pipe(p: *mut i32) -> i32;
    fn fork() -> i32;
    fn dup2(f: i32, t: i32) -> i32;
    fn close(f: i32) -> i32;
    fn execvp(p: *const u8, args: *const *const u8) -> i32;
    fn read(f: i32, p: P, n: U) -> isize;
    fn waitpid(pid: i32, status: *mut i32, flags: i32) -> i32;
    fn access(p: *const u8, mode: i32) -> i32;
    fn mkstemp(p: P) -> i32;
    fn rename(a: P, b: P) -> i32;
    fn unlink(a: P) -> i32;
    fn dlopen(name: *const u8, flags: i32) -> P;
    fn dlsym(handle: P, name: *const u8) -> P;

}
#[link(name = "libX11.so.6", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn XOpenDisplay(p: P) -> P;
    fn XDefaultScreen(d: P) -> i32;
    fn XDefaultVisual(d: P, s: i32) -> P;
    fn XDefaultDepth(d: P, s: i32) -> i32;
    fn XDefaultRootWindow(d: P) -> U;
    fn XCreateSimpleWindow(d: P, r: U, x: i32, y: i32, w: i32, h: i32, b: i32, fg: U, bg: U) -> U;
    fn XStoreName(d: P, w: U, s: *const u8) -> i32;
    fn XSelectInput(d: P, w: U, mask: U) -> i32;
    fn XInternAtom(d: P, s: *const u8, b: i32) -> U;
    fn XSetWMProtocols(d: P, w: U, p: *mut U, n: i32) -> i32;
    fn XMapWindow(d: P, w: U) -> i32;
    fn XCreateGC(d: P, w: U, m: U, v: P) -> P;
    fn XSetForeground(d: P, g: P, c: U) -> i32;
    fn XFillRectangle(d: P, w: U, g: P, x: i32, y: i32, a: i32, b: i32) -> i32;
    fn XDrawString(d: P, w: U, g: P, x: i32, y: i32, s: *const u8, n: i32) -> i32;
    fn XNextEvent(d: P, e: *mut U) -> i32;
    fn XLookupString(e: *mut U, p: P, n: i32, k: *mut U, c: P) -> i32;
    fn XLookupKeysym(e: *mut U, i: i32) -> U;
    fn XCreateImage(
        d: P,
        v: P,
        depth: i32,
        fmt: i32,
        off: i32,
        data: P,
        w: i32,
        h: i32,
        pad: i32,
        stride: i32,
    ) -> P;
    fn XPutImage(d: P, w: U, g: P, img: P, sx: i32, sy: i32, x: i32, y: i32, a: i32, b: i32)
        -> i32;
    fn XFlush(d: P) -> i32;
}
macro_rules! z {
    ($s:literal) => {
        concat!($s, "\0").as_ptr()
    };
}
macro_rules! api {
    ($lib:expr,$f:ident,$sig:ty) => {
        transmute::<P, $sig>(dlsym($lib, concat!(stringify!($f), "\0").as_ptr()))
    };
}
unsafe fn alloc(n: U) -> P {
    let p = mmap(null_mut(), n, 3, 34, -1, 0);
    if p as U == U::MAX {
        _exit(12)
    }
    p
}
#[derive(Clone, Copy)]
struct Image {
    rle: *mut u64,
    p: *mut u32,
    w: i32,
    h: i32,
}
const EMPTY: Image = Image {
    rle: null_mut(),
    p: null_mut(),
    w: 0,
    h: 0,
};
impl Image {
    fn len(self) -> U {
        (self.w * self.h) as U
    }
    unsafe fn new(w: i32, h: i32) -> Self {
        Self {
            p: alloc((w * h * 4) as U).cast(),
            rle: alloc(((w * h) as U).div_ceil(1024) * 64).cast(),
            w,
            h,
        }
    }
    unsafe fn at(self, x: i32, y: i32) -> *mut u32 {
        self.p.add((y * self.w + x) as U)
    }
    // A 4 KiB page can be replaced by up to eight (exclusive end, ARGB)
    // pairs. A zero first word denotes raw storage, including lazy white pages.
    unsafe fn get(self, i: U) -> u32 {
        let p = self.rle.add((i / 1024) * 8);
        if *p == 0 {
            return *self.p.add(i);
        }
        let offset = (i % 1024) as u64;
        for j in 0..8 {
            let pair = *p.add(j);
            if offset < (pair >> 32) {
                return pair as u32;
            }
        }
        unreachable!()
    }
    unsafe fn pixel(self, x: i32, y: i32) -> u32 {
        self.get((y * self.w + x) as U)
    }
    unsafe fn expand(self, i: U) {
        let page = i / 1024;
        let p = self.rle.add(page * 8);
        if *p == 0 {
            return;
        }
        let mut from = 0;
        for j in 0..8 {
            let pair = *p.add(j);
            let end = (pair >> 32) as U;
            if end == 0 {
                break;
            }
            let value = pair as u32;
            core::slice::from_raw_parts_mut(self.p.add(page * 1024 + from), end - from).fill(value);
            from = end;
        }
        *p = 0;
    }
    // Only call on a newly populated or expanded page. A successful pack
    // lets the caller release the original page with MADV_DONTNEED.
    unsafe fn pack(self, page: U) -> bool {
        let offset = page * 1024;
        let len = (self.len() - offset).min(1024);
        self.pack_from(page, self.p.add(offset), len)
    }
    unsafe fn pack_from(self, page: U, src: *const u32, len: U) -> bool {
        let pixels = core::slice::from_raw_parts(src, len);
        let mut record = [0u64; 8];
        let mut start = 0;
        for entry in &mut record {
            let v = pixels[start];
            while start < len && pixels[start] == v {
                start += 1
            }
            *entry = ((start as u64) << 32) | v as u64;
            if start == len {
                if record[0] != ((len as u64) << 32) {
                    copy_nonoverlapping(record.as_ptr(), self.rle.add(page * 8), 8);
                }
                return true;
            }
        }
        false
    }
    unsafe fn pack_all(self) {
        let mut start = 0;
        let pages = self.len().div_ceil(1024);
        for page in 0..=pages {
            if page == pages || !self.pack(page) {
                if page > start {
                    madvise(self.p.add(start * 1024).cast(), (page - start) * 4096, 4);
                }
                start = page + 1;
            }
        }
    }
    unsafe fn free(self) {
        if self.w > 0 {
            munmap(self.p.cast(), self.len() * 4);
            munmap(self.rle.cast(), self.len().div_ceil(1024) * 64);
        }
    }
}
static mut IM: Image = EMPTY;
static mut MASK: P = null_mut();
static mut INK: u32 = 0x11151e;
static mut SIZE: i32 = 5;
static mut TOOL: i32 = 0;
static mut FILL: bool = false;
static mut DRAG: bool = false;
static mut START: (i32, i32) = (0, 0);
static mut LAST: (i32, i32) = (0, 0);
static mut BOX: [i32; 4] = [12000, 12000, 0, 0];
static mut PATH: [u8; 4096] = [0; 4096];
static mut REV: U = 0;
static mut SAVED: U = 0;
static mut NEXT: U = 1;
static mut SCALE: i32 = 8;
static mut OX: i32 = 0;
static mut OY: i32 = 0;
fn valid(w: i32, h: i32) -> bool {
    w > 0 && h > 0 && w <= 12000 && h <= 12000 && w * h <= 16000000
}
// Canvas words are complemented straight ARGB. Anonymous zero pages represent opaque white.
unsafe fn install(im: Image) {
    if !MASK.is_null() {
        munmap(MASK, IM.len());
    }
    IM = im;
    MASK = alloc(im.len());
    SCALE = 8;
    OX = 0;
    OY = 0;
}
#[derive(Clone, Copy)]
struct Change {
    image: Image,
    data: *mut u32,
    words: U,
    rev: U,
}
const NONE: Change = Change {
    image: EMPTY,
    data: null_mut(),
    words: 0,
    rev: 0,
};
static mut HIST: [Change; 30] = [NONE; 30];
static mut COUNT: U = 0;
static mut POS: U = 0;
unsafe fn discard(i: U) {
    let c = HIST[i];
    c.image.free();
    if c.words > 0 {
        if c.words < 1024 {
            free(c.data.cast())
        } else {
            munmap(c.data.cast(), 4 * c.words);
        }
    }
    HIST[i] = NONE;
}
unsafe fn reset(im: Image) {
    for i in 0..COUNT {
        discard(i)
    }
    POS = 0;
    COUNT = 0;
    IM.free();
    install(im);
    REV = 0;
    SAVED = 0;
    PATH.fill(0);
}
unsafe fn push(mut c: Change) {
    for i in POS..COUNT {
        discard(i)
    }
    COUNT = POS;
    let mut bytes = 4 * (c.image.len() + c.words);
    for h in &HIST[..COUNT] {
        bytes += 4 * (h.image.len() + h.words)
    }
    while COUNT > 0 && (COUNT == 30 || bytes > 24 * 1024 * 1024) {
        bytes -= 4 * (HIST[0].image.len() + HIST[0].words);
        discard(0);
        HIST.rotate_left(1);
        COUNT -= 1;
    }
    c.rev = REV;
    HIST[COUNT] = c;
    COUNT += 1;
    POS = COUNT;
    REV = NEXT;
    NEXT += 1;
}
// Linux x86-64: a page holds 1024 ARGB words. Inspect only pages touched
// by these ordered runs. Release packed and white pages in batches.
unsafe fn reclaim(data: *mut u32, words: U) {
    let mut next = 0;
    let mut start = 0;
    let mut count = 0;
    for k in (0..words).step_by(3) {
        let first = *data.add(k) as U;
        let end = (first + *data.add(k + 1) as U + 1023) / 1024;
        for page in (first / 1024).max(next)..end {
            if IM.pack(page) {
                if count > 0 && start + count != page {
                    madvise(IM.p.add(start * 1024).cast(), count * 4096, 4);
                    count = 0;
                }
                if count == 0 {
                    start = page
                }
                count += 1;
            }
        }
        next = end;
    }
    if count > 0 {
        madvise(IM.p.add(start * 1024).cast(), count * 4096, 4);
    }
}
unsafe fn history(redo: bool) {
    if redo && POS == COUNT || !redo && POS == 0 {
        return;
    }
    if !redo {
        POS -= 1
    }
    let c = &mut HIST[POS];
    core::mem::swap(&mut c.rev, &mut REV);
    if c.image.w != 0 {
        let old = IM;
        install(c.image);
        c.image = old;
    } else {
        let mut k = 0;
        while k < c.words {
            let start = *c.data.add(k) as U;
            let n = *c.data.add(k + 1) as U;
            let v = *c.data.add(k + 2);
            for i in start..start + n {
                IM.expand(i);
                *IM.p.add(i) ^= v;
            }
            k += 3;
        }
        reclaim(c.data, c.words);
    }
    if redo {
        POS += 1
    }
}
unsafe fn transform(x: i32, y: i32, w: i32, h: i32, crop: bool) {
    if !valid(w, h) {
        return;
    }
    let next = Image::new(w, h);
    for j in 0..h {
        for i in 0..w {
            let v = if crop {
                IM.pixel(x + i, y + j)
            } else {
                IM.pixel(i * IM.w / w, j * IM.h / h)
            };
            if v != 0 {
                *next.at(i, j) = v;
            }
        }
    }
    push(Change { image: IM, ..NONE });
    next.pack_all();
    install(next);
}
unsafe fn mark(x: i32, y: i32) {
    if x >= 0 && y >= 0 && x < IM.w && y < IM.h {
        *MASK.add((y * IM.w + x) as U) = 255;
    }
}
unsafe fn bounds(x: i32, y: i32, r: i32) {
    BOX = [
        BOX[0].min((x - r).max(0)),
        BOX[1].min((y - r).max(0)),
        BOX[2].max((x + r + 1).min(IM.w)),
        BOX[3].max((y + r + 1).min(IM.h)),
    ];
}
// Every scanline of a segment swept by a round brush is a single interval.
// Keep the exact integer centres and even-size bias of the original brush.
static mut EXTENT: [i32; 200] = [0; 200];
static mut DIAMETER: i32 = 0;
unsafe fn line(x: i32, y: i32, u: i32, v: i32) {
    let d = SIZE;
    let r = d / 2;
    let bias = 1 - d % 2;
    bounds(x, y, r);
    bounds(u, v, r);
    if DIAMETER != d {
        for j in 0..d {
            let dy = 2 * (j - r) + bias;
            let mut right = r - bias;
            while (2 * right + bias).pow(2) + dy * dy > d * d {
                right -= 1
            }
            EXTENT[j as U] = right;
        }
        DIAMETER = d;
    }
    let n = (u - x).abs().max((v - y).abs()).max(1);
    let t = (y.min(v) - r).max(0);
    let b = (y.max(v) + r - bias).min(IM.h - 1);
    // Only the first and last dab at a given centre height can extend the span.
    let height = (v - y).abs();
    for row in t..=b {
        let mut left = IM.w;
        let mut right = -1;
        let lo = (row - r + bias).max(y.min(v));
        let hi = (row + r).min(y.max(v));
        for cy in lo..=hi {
            let radius = EXTENT[(row - cy + r) as U];
            let (a, z) = if height == 0 {
                (x, u)
            } else {
                let k = (cy - y).abs();
                let first = (k * n + height - 1) / height;
                let last = (((k + 1) * n - 1) / height).min(n);
                (x + (u - x) * first / n, x + (u - x) * last / n)
            };
            left = left.min(a.min(z) - radius - bias);
            right = right.max(a.max(z) + radius);
        }
        let start = left.max(0);
        let end = right.min(IM.w - 1);
        if start <= end {
            write_bytes(
                MASK.add((row * IM.w + start) as U),
                255,
                (end - start + 1) as U,
            )
        }
    }
}
unsafe fn wipe() {
    madvise(MASK, IM.len(), 4);
    BOX = [12000, 12000, 0, 0];
}
unsafe fn stroke(u: i32, v: i32) {
    let (x, y) = START;
    if TOOL < 2 {
        line(LAST.0, LAST.1, u, v)
    } else {
        wipe();
        let (l, r, t, b) = (x.min(u), x.max(u), y.min(v), y.max(v));
        bounds(l, t, SIZE);
        bounds(r, b, SIZE);
        match TOOL {
            2 => line(x, y, u, v),
            3 if !FILL => {
                line(l, t, r, t);
                line(l, b, r, b);
                line(l, t, l, b);
                line(r, t, r, b);
            }
            3 => {
                for j in t..=b {
                    write_bytes(MASK.add((j * IM.w + l) as U), 255, (r - l + 1) as U)
                }
            }
            4 => {
                let a = (r - l + 1) as i64;
                let d = (b - t + 1) as i64;
                let ai = (a - 2 * SIZE as i64).max(0);
                let di = (d - 2 * SIZE as i64).max(0);
                for j in t..=b {
                    let yy = ((2 * j - t - b) as i64).pow(2);
                    for i in l..=r {
                        let xx = ((2 * i - l - r) as i64).pow(2);
                        if xx * d * d + yy * a * a <= a * a * d * d
                            && (FILL || xx * di * di + yy * ai * ai >= ai * ai * di * di)
                        {
                            mark(i, j)
                        }
                    }
                }
            }
            6 => {
                for i in l..=r {
                    mark(i, t);
                    mark(i, b)
                }
                for j in t..=b {
                    mark(l, j);
                    mark(r, j)
                }
            }
            _ => (),
        }
    }
    LAST = (u, v);
}
unsafe fn paint(i: U, old: u32) -> u32 {
    let a = *MASK.add(i) as u32;
    if a == 0 {
        return old;
    }
    if TOOL == 6 {
        return old ^ 0x0088ffff;
    }
    let c = if TOOL == 1 { 0 } else { INK ^ 0xffffff };
    if a == 255 {
        return c;
    }
    let mut out = 0;
    for shift in [0, 8, 16, 24] {
        out |=
            ((((old >> shift) & 255) * (255 - a) + ((c >> shift) & 255) * a + 127) / 255) << shift;
    }
    out
}
// Reversible XOR runs. Count before allocation so a small mark costs just one page.
unsafe fn runs(out: *mut u32) -> U {
    let [l, t, r, b] = BOX;
    let mut k = 0;
    let mut expanded_until = 0;
    for y in t..b {
        let mut prev = 0;
        for x in l..r {
            let i = (y * IM.w + x) as U;
            if *MASK.add(i) == 0 {
                prev = 0;
                continue;
            }
            let p = IM.p.add(i);
            let old = if i < expanded_until { *p } else { IM.get(i) };
            let delta = old ^ paint(i, old);
            if delta != 0 {
                if i >= expanded_until {
                    if out.is_null() {
                        IM.expand(i)
                    }
                    expanded_until = (i / 1024 + 1) * 1024;
                }
                if delta != prev {
                    if !out.is_null() {
                        *out.add(k) = i as u32;
                        *out.add(k + 1) = 0;
                        *out.add(k + 2) = delta;
                    }
                    k += 3;
                }
                if !out.is_null() {
                    *out.add(k - 2) += 1;
                    *p = old ^ delta;
                }
            }
            prev = delta;
        }
    }
    k
}
unsafe fn commit() {
    let n = runs(null_mut());
    if n > 0 {
        if n > IM.len() + 1024 {
            let old = IM;
            let next = Image::new(old.w, old.h);
            for i in 0..old.len() {
                let v = paint(i, old.get(i));
                if v != 0 {
                    *next.p.add(i) = v
                }
            }
            push(Change { image: old, ..NONE });
            next.pack_all();
            install(next);
        } else {
            let data: *mut u32 = if n < 1024 {
                malloc(n * 4)
            } else {
                alloc(n * 4)
            }
            .cast();
            if data.is_null() {
                _exit(12)
            }
            runs(data);
            reclaim(data, n);
            push(Change {
                data,
                words: n,
                ..NONE
            });
        }
    }
    wipe()
}
// Load codecs only while reading or writing.
unsafe fn shared(n: U) -> P {
    let p = mmap(null_mut(), n, 3, 33, -1, 0);
    if p as U == U::MAX {
        _exit(12)
    }
    p
}
unsafe fn finished(pid: i32) -> bool {
    let mut status = 1;
    pid > 0 && waitpid(pid, &mut status, 0) == pid && status == 0
}
// Each codec invocation has its own GLib registry and allocator.
// The child publishes width, height and decoded pixels in a temporary shared map.
unsafe fn codec(path: P, save: bool) -> bool {
    let capacity = 64000008;
    let buf = if save { null_mut() } else { shared(capacity) };
    let pid = fork();
    if pid == 0 {
        let lib = dlopen(z!("libgdk_pixbuf-2.0.so.0"), 1);
        _exit(if !lib.is_null() && convert(lib, path, save, buf) {
            0
        } else {
            1
        })
    }
    let ok = finished(pid);
    if !save {
        if ok {
            let w = *buf.cast::<i32>();
            let h = *buf.cast::<i32>().add(1);
            if !valid(w, h) {
                munmap(buf, capacity);
                return false;
            }
            let im = Image::new(w, h);
            // Encode directly from the decoder, without a second full raster.
            for page in 0..im.len().div_ceil(1024) {
                let offset = page * 1024;
                let len = (im.len() - offset).min(1024);
                let src = buf.cast::<u32>().add(offset + 2);
                if !im.pack_from(page, src, len) {
                    copy_nonoverlapping(src, im.p.add(offset), len);
                }
            }
            reset(im);
        }
        munmap(buf, capacity);
    }
    ok
}
unsafe fn convert(lib: P, path: P, save: bool, shared_pixels: P) -> bool {
    let free = api!(lib, g_object_unref, unsafe extern "C" fn(P));
    let pixels = api!(lib, gdk_pixbuf_get_pixels, unsafe extern "C" fn(P) -> P);
    let stride = api!(
        lib,
        gdk_pixbuf_get_rowstride,
        unsafe extern "C" fn(P) -> i32
    );
    let channels = api!(
        lib,
        gdk_pixbuf_get_n_channels,
        unsafe extern "C" fn(P) -> i32
    );
    if save {
        let name = CStr::from_ptr(path.cast()).to_bytes();
        let ext = name.rsplit(|&x| x == 46).next().unwrap_or(&[]);
        let png = ext.eq_ignore_ascii_case(b"png");
        let jpg = ext.eq_ignore_ascii_case(b"jpg") || ext.eq_ignore_ascii_case(b"jpeg");
        if !png && !jpg && !ext.eq_ignore_ascii_case(b"bmp") {
            return false;
        }
        let make = api!(
            lib,
            gdk_pixbuf_new,
            unsafe extern "C" fn(i32, i32, i32, i32, i32) -> P
        );
        let buf = make(0, png as i32, 8, IM.w, IM.h);
        if buf.is_null() {
            return false;
        }
        let n = channels(buf);
        let base = pixels(buf);
        let row = stride(buf);
        for y in 0..IM.h {
            for x in 0..IM.w {
                let p = base.add((y * row + x * n) as U);
                let v = !IM.pixel(x, y);
                let a = v >> 24;
                for j in 0..3 {
                    let c = (v >> (16 - j * 8)) & 255;
                    *p.add(j) = if png {
                        c
                    } else {
                        (a * c + 255 * (255 - a) + 127) / 255
                    } as u8
                }
                if png {
                    *p.add(3) = a as u8
                }
            }
        }
        let mut tmp = [0u8; 4140];
        snprintf(tmp.as_mut_ptr(), tmp.len(), z!("%s.XXXXXX"), path);
        let p = tmp.as_mut_ptr();
        let fd = mkstemp(p);
        if fd < 0 {
            free(buf);
            return false;
        }
        close(fd);
        let savev = api!(
            lib,
            gdk_pixbuf_savev,
            unsafe extern "C" fn(P, P, *const u8, *const *const u8, *const *const u8, P) -> i32
        );
        let keys = [z!("quality"), null()];
        let vals = [z!("95"), null()];
        let ok = savev(
            buf,
            p,
            if png {
                z!("png")
            } else if jpg {
                z!("jpeg")
            } else {
                z!("bmp")
            },
            if jpg { keys.as_ptr() } else { null() },
            if jpg { vals.as_ptr() } else { null() },
            null_mut(),
        ) != 0
            && rename(p, path) == 0;
        if !ok {
            unlink(p);
        }
        free(buf);
        ok
    } else {
        let info = api!(
            lib,
            gdk_pixbuf_get_file_info,
            unsafe extern "C" fn(P, *mut i32, *mut i32) -> P
        );
        let mut w = 0;
        let mut h = 0;
        if info(path, &mut w, &mut h).is_null() || !valid(w, h) {
            return false;
        }
        let load = api!(
            lib,
            gdk_pixbuf_new_from_file,
            unsafe extern "C" fn(P, P) -> P
        );
        let raw = load(path, null_mut());
        if raw.is_null() {
            return false;
        }
        let orient = api!(
            lib,
            gdk_pixbuf_apply_embedded_orientation,
            unsafe extern "C" fn(P) -> P
        );
        let buf = orient(raw);
        free(raw);
        if buf.is_null() {
            return false;
        }
        w = api!(lib, gdk_pixbuf_get_width, unsafe extern "C" fn(P) -> i32)(buf);
        h = api!(lib, gdk_pixbuf_get_height, unsafe extern "C" fn(P) -> i32)(buf);
        if !valid(w, h) {
            free(buf);
            return false;
        }
        *shared_pixels.cast::<i32>() = w;
        *shared_pixels.cast::<i32>().add(1) = h;
        let img = Image {
            rle: null_mut(),
            p: shared_pixels.add(8).cast(),
            w,
            h,
        };
        let n = channels(buf);
        let base = pixels(buf);
        let row = stride(buf);
        for y in 0..h {
            for x in 0..w {
                let p = base.add((y * row + x * n) as U);
                let v = !u32::from_be_bytes([
                    if n == 4 { *p.add(3) } else { 255 },
                    *p,
                    *p.add(1),
                    *p.add(2),
                ]);
                if v != 0 {
                    *img.at(x, y) = v
                }
            }
        }
        free(buf);
        true
    }
}
unsafe fn dialog(kind: *const u8, msg: *const u8, extra: *const u8) -> Option<[u8; 4096]> {
    let args = [
        z!("kdialog"),
        z!("--title"),
        z!("NitroPaint Ultra Lite"),
        kind,
        msg,
        extra,
        null(),
    ];
    let mut f = [0; 2];
    if pipe(f.as_mut_ptr()) != 0 {
        return None;
    }
    let pid = fork();
    if pid == 0 {
        close(f[0]);
        dup2(f[1], 1);
        close(f[1]);
        execvp(args[0], args.as_ptr());
        _exit(127)
    }
    close(f[1]);
    if pid < 0 {
        close(f[0]);
        return None;
    }
    let mut buf = [0u8; 4096];
    let mut used = 0;
    while used < 4095 {
        let n = read(f[0], buf.as_mut_ptr().add(used), 4095 - used);
        if n <= 0 {
            break;
        }
        used += n as U
    }
    close(f[0]);
    let mut status = 1;
    if waitpid(pid, &mut status, 0) != pid || status != 0 || used >= 4095 {
        if status == 127 * 256 {
            return prompt("Caminho da imagem (.png, .jpg ou .bmp)", b"", true);
        }
        return None;
    }
    if used > 0 && buf[used - 1] == 10 {
        buf[used - 1] = 0
    }
    Some(buf)
}
// Draw short prompts in the existing window. No new display or toolkit.
unsafe fn prompt(title: &str, initial: &[u8], input: bool) -> Option<[u8; 4096]> {
    let mut buf = [0u8; 4096];
    let mut n = initial.len().min(4094);
    buf[..n].copy_from_slice(&initial[..n]);
    let mut selected = n > 0;
    loop {
        let x = (WW - 520) / 2;
        let y = (WH - 148) / 2;
        rect(x - 1, y - 1, 522, 150, ACCENT);
        rect(x, y, 520, 148, NAVY);
        label(x + 20, y + 30, title.as_bytes(), WHITE);
        if input {
            rect(x + 20, y + 46, 480, 32, PANEL);
            let mut shown = [0u8; 4096];
            let mut len = 0;
            if let Ok(s) = core::str::from_utf8(&buf[..n]) {
                for c in s.chars() {
                    shown[len] = if c as u32 > 255 { 63 } else { c as u8 };
                    len += 1
                }
            }
            let start = len.saturating_sub(75);
            if selected {
                rect(x + 26, y + 51, 6 * (len - start) as i32, 21, 0x336990)
            }
            label(x + 26, y + 66, &shown[start..len], WHITE);
            rect(x + 27 + 6 * (len - start) as i32, y + 53, 1, 17, ACCENT);
        }
        button(x + 260, y + 100, 110, "Cancelar", false);
        button(x + 380, y + 100, 120, "Confirmar", true);
        let mut e = [0usize; 24];
        XNextEvent(D, e.as_mut_ptr());
        let a = core::slice::from_raw_parts(e.as_ptr().cast::<i32>(), 48);
        match a[0] {
            2 => {
                let mut k = 0usize;
                let mut bytes = [0u8; 16];
                let mods = a[20];
                let count =
                    XLookupString(e.as_mut_ptr(), bytes.as_mut_ptr(), 16, &mut k, null_mut());
                match k {
                    0xff1b => return None,
                    0xff0d | 0xff8d => return Some(buf),
                    _ if !input => (),
                    97 | 65 if mods & 4 != 0 => selected = true,
                    0xff08 | 0xffff => {
                        if selected {
                            n = 0
                        } else if n > 0 {
                            n -= 1;
                            while n > 0 && buf[n] & 192 == 128 {
                                n -= 1
                            }
                        }
                        buf[n] = 0;
                        selected = false;
                    }
                    _ if count == 1 && bytes[0] >= 32 && mods & 4 == 0 => {
                        if selected {
                            n = 0;
                            selected = false
                        }
                        if n < 4093 {
                            n += (bytes[0] as char).encode_utf8(&mut buf[n..]).len();
                            buf[n] = 0;
                        }
                    }
                    _ => (),
                }
            }
            4 if a[21] == 1 && (y + 100..y + 128).contains(&a[17]) => {
                if (x + 260..x + 370).contains(&a[16]) {
                    return None;
                }
                if (x + 380..x + 500).contains(&a[16]) {
                    return Some(buf);
                }
            }
            12 if a[14] == 0 => redraw(),
            22 => {
                WW = a[14];
                WH = a[15];
                redraw()
            }
            33 if e[7] == QUIT => return None,
            _ => (),
        }
    }
}

unsafe fn error() {
    prompt(
        "Falha. Confira formato, caminho e tamanho (16 MP, lado ate 12000 px).",
        b"",
        false,
    );
}
unsafe fn confirm() -> bool {
    REV == SAVED || prompt("Descartar as alteracoes sem salvar?", b"", false).is_some()
}
unsafe fn file(save: bool, choose: bool) {
    if !save && !confirm() {
        return;
    }
    let mut path = PATH;
    if choose || path[0] == 0 {
        let Some(p) = dialog(
            if save {
                z!("--getsavefilename")
            } else {
                z!("--getopenfilename")
            },
            if save { z!("Desenho.png") } else { z!(".") },
            z!("Imagens (*.png *.jpg *.jpeg *.bmp *.PNG *.JPG *.JPEG *.BMP)"),
        ) else {
            return;
        };
        path = p;
        if save
            && access(path.as_ptr(), 0) == 0
            && prompt("Substituir arquivo existente?", b"", false).is_none()
        {
            return;
        }
    }
    if codec(path.as_mut_ptr(), save) {
        PATH = path;
        SAVED = REV
    } else {
        error()
    }
}
unsafe fn dimensions(new: bool) {
    if new && !confirm() {
        return;
    }
    let mut fmt = [0; 64];
    snprintf(fmt.as_mut_ptr(), 64, z!("%dx%d"), IM.w, IM.h);
    if let Some(p) = prompt(
        "Largura x altura em pixels",
        CStr::from_ptr(fmt.as_ptr().cast()).to_bytes(),
        true,
    ) {
        let (mut w, mut h) = (0, 0);
        if sscanf(p.as_ptr(), z!("%d x%d"), &mut w, &mut h) == 2 && valid(w, h) {
            if new {
                reset(Image::new(w, h))
            } else {
                transform(0, 0, w, h, false)
            }
        } else {
            error()
        }
    }
}
unsafe fn text(x: i32, y: i32) {
    let Some(s) = prompt("Texto para inserir", b"", true) else {
        return;
    };
    let stride = (IM.w + 3) & !3;
    let pixels = shared((stride * IM.h) as U);
    let pid = fork();
    if pid == 0 {
        let lib = dlopen(z!("libcairo.so.2"), 1);
        if lib.is_null() {
            _exit(1)
        }
        let surf = api!(
            lib,
            cairo_image_surface_create_for_data,
            unsafe extern "C" fn(P, i32, i32, i32, i32) -> P
        )(pixels, 2, IM.w, IM.h, stride);
        let c = api!(lib, cairo_create, unsafe extern "C" fn(P) -> P)(surf);
        api!(lib, cairo_set_font_size, unsafe extern "C" fn(P, f64))(c, SIZE as f64);
        api!(lib, cairo_move_to, unsafe extern "C" fn(P, f64, f64))(c, x as f64, (y + SIZE) as f64);
        api!(lib, cairo_show_text, unsafe extern "C" fn(P, *const u8))(c, s.as_ptr());
        api!(lib, cairo_destroy, unsafe extern "C" fn(P))(c);
        api!(lib, cairo_surface_destroy, unsafe extern "C" fn(P))(surf);
        _exit(0)
    }
    if !finished(pid) {
        munmap(pixels, (stride * IM.h) as U);
        error();
        return;
    }
    for j in 0..IM.h {
        for i in 0..IM.w {
            let a = *pixels.add((j * stride + i) as U);
            if a > 0 {
                bounds(i, j, 0);
                *MASK.add((j * IM.w + i) as U) = a
            }
        }
    }
    munmap(pixels, (stride * IM.h) as U);
    commit();
}
static mut D: P = null_mut();
static mut QUIT: U = 0;
static mut WIN: U = 0;
static mut GC: P = null_mut();
static mut XI: P = null_mut();
static mut WW: i32 = 1024;
static mut WH: i32 = 700;
const TOP: i32 = 118;
const NAVY: U = 0x11151e;
const PANEL: U = 0x222d40;
const ACCENT: U = 0x61e3bf;
const WHITE: U = 0xe0e7f5;
const PALETTE: [u32; 16] = [
    0x11151e, 0x68778d, 0xcbd6e6, 0xffffff, 0xf75369, 0xff964c, 0xffd45a, 0x50d885, 0x16b9ae,
    0x479cff, 0x574be0, 0xb168fc, 0xf779bd, 0x884d36, 0x124c68, 0x000000,
];
const ACTIONS: [&str; 7] = [
    "Novo",
    "Abrir",
    "Salvar",
    "Salvar como",
    "Desfazer",
    "Refazer",
    "Dimensoes",
];
const TOOLS: [&str; 8] = [
    "Pincel",
    "Borracha",
    "Linha",
    "Retangulo",
    "Elipse",
    "Texto",
    "Recortar",
    "Conta-gotas",
];
unsafe fn rect(x: i32, y: i32, w: i32, h: i32, c: U) {
    if w > 0 && h > 0 {
        XSetForeground(D, GC, c);
        XFillRectangle(D, WIN, GC, x, y, w, h);
    }
}
unsafe fn label(x: i32, y: i32, s: &[u8], c: U) {
    XSetForeground(D, GC, c);
    XDrawString(D, WIN, GC, x, y, s.as_ptr(), s.len() as i32);
}
unsafe fn button(x: i32, y: i32, w: i32, s: &str, on: bool) {
    rect(x, y, w, 28, if on { ACCENT } else { PANEL });
    label(
        x + w / 2 - 3 * s.len() as i32,
        y + 18,
        s.as_bytes(),
        if on { NAVY } else { WHITE },
    );
}
unsafe fn ui() {
    rect(0, 0, WW, TOP, NAVY);
    label(15, 24, b"NITRO / PAINT", ACCENT);
    for (i, s) in ACTIONS.iter().enumerate() {
        button(116 + i as i32 * 90, 6, 85, s, i == 2)
    }
    for (i, s) in TOOLS.iter().enumerate() {
        button(12 + i as i32 * 88, 43, 83, s, TOOL == i as i32)
    }
    button(716, 43, 92, "Preencher", FILL);
    for (i, c) in PALETTE.iter().enumerate() {
        let x = 12 + i as i32 * 28;
        if *c == INK {
            rect(x - 2, 79, 26, 28, ACCENT)
        }
        rect(x, 81, 22, 24, *c as U);
    }
    rect(466, 80, 54, 26, INK as U);
    label(525, 97, b"Cor", WHITE);
    button(558, 79, 30, "-", false);
    button(630, 79, 30, "+", false);
    button(676, 79, 30, "-", false);
    button(709, 79, 58, "100%", false);
    button(770, 79, 30, "+", false);
    let mut buf = [0; 4300];
    let n = snprintf(buf.as_mut_ptr(), 64, z!("%d px"), SIZE);
    label(593, 97, &buf[..n as U], WHITE);
    rect(0, WH - 26, WW, 26, NAVY);
    let n=snprintf(buf.as_mut_ptr(),256,z!("%d x %d px    |    %g%%    |    Historico %d/%d    |    Ctrl+S salvar    Ctrl+Z desfazer    Setas mover    Esc cancelar"),IM.w,IM.h,SCALE as f64*12.5,POS as i32,COUNT as i32);
    label(15, WH - 9, &buf[..n as U], ACCENT);
    snprintf(
        buf.as_mut_ptr(),
        buf.len(),
        z!("%s%s - NitroPaint Ultra Lite"),
        if REV != SAVED { z!("* ") } else { z!("") },
        if PATH[0] == 0 {
            z!("Sem titulo")
        } else {
            PATH.as_ptr()
        },
    );
    XStoreName(D, WIN, buf.as_ptr());
}
const WIDTH: i32 = 1024;
const ROWS: i32 = 4;
static mut STRIP: [u32; (WIDTH * ROWS) as U] = [0; (WIDTH * ROWS) as U];
unsafe fn origin() -> (i32, i32, i32, i32) {
    let w = (IM.w * SCALE + 7) / 8;
    let h = (IM.h * SCALE + 7) / 8;
    let vw = WW.max(1);
    let vh = (WH - TOP - 26).max(1);
    OX = OX.clamp(0, (w - vw).max(0));
    OY = OY.clamp(0, (h - vh).max(0));
    (
        (vw - w).max(0) / 2 - OX,
        TOP + (vh - h).max(0) / 2 - OY,
        w,
        h,
    )
}
unsafe fn render(l: i32, t: i32, r: i32, b: i32) {
    let (x, y, w, h) = origin();
    let mut left = (x + l.max(0) * SCALE / 8).max(0);
    let top = (y + t.max(0) * SCALE / 8).max(TOP);
    let right = (x + w).min(WW).min(x + (r * SCALE + 7) / 8);
    let bottom = (y + h).min(WH - 26).min(y + (b * SCALE + 7) / 8);
    let shift = SCALE.trailing_zeros();
    while left < right {
        let width = WIDTH.min(right - left);
        let mut j = top;
        while j < bottom {
            let rows = ROWS.min(bottom - j);
            for dy in 0..rows {
                let sy = ((j + dy - y) * 8) >> shift;
                for dx in 0..width {
                    let sx = ((left + dx - x) * 8) >> shift;
                    let i = (sy * IM.w + sx) as U;
                    let v = if DRAG && TOOL != 6 && *MASK.add(i) == 255 {
                        if TOOL == 1 {
                            0
                        } else {
                            INK ^ 0xffffff
                        }
                    } else {
                        let raw = IM.get(i);
                        if DRAG {
                            paint(i, raw)
                        } else {
                            raw
                        }
                    };
                    let mut color = !v & 0xffffff;
                    if v >> 24 != 0 {
                        let a = 255 - (v >> 24);
                        let bg = if (sx / 8 + sy / 8) % 2 == 0 { 210 } else { 245 };
                        color = 0;
                        for s in [0, 8, 16] {
                            color |= ((((!v >> s) & 255) * a + bg * (255 - a)) / 255) << s;
                        }
                    }
                    STRIP[(dy * WIDTH + dx) as U] = color;
                }
            }
            XPutImage(D, WIN, GC, XI, 0, 0, left, j, width, rows);
            j += rows;
        }
        left += width;
    }
}
unsafe fn redraw() {
    let (x, y, w, h) = origin();
    let bg = 0x303b50;
    rect(0, TOP, WW, y - TOP, bg);
    rect(0, y + h, WW, WH - 26 - y - h, bg);
    rect(0, TOP, x, WH - TOP - 26, bg);
    rect(x + w, TOP, WW - x - w, WH - TOP - 26, bg);
    render(0, 0, IM.w, IM.h);
    ui();
}
unsafe fn zoom(k: i32) {
    let old = SCALE;
    SCALE = match k {
        -1 => (old / 2).max(1),
        1 => (old * 2).min(64),
        _ => 8,
    };
    OX = ((OX + WW / 2) * SCALE / old - WW / 2).max(0);
    let h = (WH - TOP - 26).max(1);
    OY = ((OY + h / 2) * SCALE / old - h / 2).max(0);
}
unsafe fn toolbar(x: i32, y: i32) {
    if (6..34).contains(&y) && x >= 116 {
        match (x - 116) / 90 {
            0 => dimensions(true),
            1 => file(false, true),
            2 => file(true, false),
            3 => file(true, true),
            4 => history(false),
            5 => history(true),
            6 => dimensions(false),
            _ => (),
        }
    } else if (43..71).contains(&y) && (12..808).contains(&x) {
        if x >= 716 {
            FILL = !FILL
        } else {
            TOOL = (x - 12) / 88;
        }
    } else if (79..107).contains(&y) {
        match x {
            12..=459 => INK = PALETTE[((x - 12) / 28) as U],
            466..=550 => {
                let mut v = [0; 16];
                snprintf(v.as_mut_ptr(), 16, z!("#%06x"), INK);
                if let Some(p) = prompt(
                    "Cor em hexadecimal (#RRGGBB)",
                    CStr::from_ptr(v.as_ptr().cast()).to_bytes(),
                    true,
                ) {
                    let mut c = 0u32;
                    if sscanf(p.as_ptr(), z!("#%x"), &mut c) == 1 {
                        INK = c & 0xffffff;
                    }
                }
            }
            558..=587 => SIZE = (SIZE - 1).max(1),
            630..=659 => SIZE = (SIZE + 1).min(200),
            588..=629 => {
                if let Some(p) = prompt("Tamanho em pixels (1 a 200)", b"", true) {
                    let mut n = 0i32;
                    if sscanf(p.as_ptr(), z!("%d"), &mut n) == 1 {
                        SIZE = n.clamp(1, 200)
                    }
                }
            }
            676..=705 => zoom(-1),
            709..=766 => zoom(0),
            770..=799 => zoom(1),
            _ => (),
        }
    }
    let controls_only = (43..71).contains(&y)
        || ((79..107).contains(&y) && matches!(x,12..=459|558..=587|630..=659));
    if controls_only {
        ui()
    } else {
        redraw()
    }
}
unsafe fn mouse(kind: i32, x: i32, y: i32, key: i32) {
    if kind == 4 && !DRAG {
        if key == 4 || key == 5 {
            zoom(if key == 4 { 1 } else { -1 });
            redraw();
            return;
        }
        if key != 1 {
            return;
        }
        if y < TOP {
            toolbar(x, y);
            return;
        }
        if y >= WH - 26 {
            return;
        }
    } else if !DRAG || kind == 5 && key != 1 {
        return;
    }
    let (ox, oy, w, h) = origin();
    let u = ((x - ox) * 8 / SCALE).clamp(0, IM.w - 1);
    let v = ((y - oy) * 8 / SCALE).clamp(0, IM.h - 1);
    if kind == 4 {
        if x < ox || y < oy || x >= ox + w || y >= oy + h {
            return;
        }
        if TOOL == 7 {
            INK = !IM.pixel(u, v) & 0xffffff;
            ui();
            return;
        }
        if TOOL == 5 {
            text(u, v);
            redraw();
            return;
        }
        START = (u, v);
        LAST = START;
        DRAG = true;
    }
    let prev = BOX;
    let (px, py) = LAST;
    if kind == 4 || LAST != (u, v) {
        stroke(u, v)
    } else if kind == 6 {
        return;
    }
    if kind == 5 {
        DRAG = false;
        if TOOL == 6 {
            let (a, b) = START;
            wipe();
            if a != u && b != v {
                transform(
                    a.min(u),
                    b.min(v),
                    (u - a).abs() + 1,
                    (v - b).abs() + 1,
                    true,
                )
            }
            redraw()
        } else {
            let [l, t, r, b] = BOX;
            commit();
            render(
                l.min(prev[0]),
                t.min(prev[1]),
                r.max(prev[2]),
                b.max(prev[3]),
            );
            ui();
        }
    } else if TOOL < 2 {
        render(
            px.min(u) - SIZE,
            py.min(v) - SIZE,
            px.max(u) + SIZE + 1,
            py.max(v) + SIZE + 1,
        );
    } else {
        render(
            prev[0].min(BOX[0]),
            prev[1].min(BOX[1]),
            prev[2].max(BOX[2]),
            prev[3].max(BOX[3]),
        );
    }
}
unsafe fn key(k: U, mods: i32) {
    if DRAG {
        if k == 0xff1b {
            wipe();
            DRAG = false;
            redraw()
        }
        return;
    }
    if mods & 4 != 0 {
        match k {
            115 => file(true, mods & 1 != 0),
            111 => file(false, true),
            110 => dimensions(true),
            122 => history(mods & 1 != 0),
            121 => history(true),
            _ => return,
        }
    } else {
        match k {
            0xff51 => OX -= 80,
            0xff53 => OX += 80,
            0xff52 => OY -= 80,
            0xff54 => OY += 80,
            91 => SIZE = (SIZE - 1).max(1),
            93 => SIZE = (SIZE + 1).min(200),
            _ => return,
        }
    }
    redraw();
}
#[no_mangle]
pub unsafe extern "C" fn main(argc: i32, argv: *const P) -> i32 {
    D = XOpenDisplay(null_mut());
    if D.is_null() {
        return 1;
    }
    let s = XDefaultScreen(D);
    let depth = XDefaultDepth(D, s);
    if depth != 24 {
        return 2;
    }
    WIN = XCreateSimpleWindow(D, XDefaultRootWindow(D), 0, 0, WW, WH, 0, 0, NAVY);
    GC = XCreateGC(D, WIN, 0, null_mut());
    XI = XCreateImage(
        D,
        XDefaultVisual(D, s),
        depth,
        2,
        0,
        STRIP.as_mut_ptr().cast(),
        WIDTH,
        ROWS,
        32,
        WIDTH * 4,
    );
    if XI.is_null() || *XI.cast::<i32>().add(12) != 32 {
        return 3;
    }
    QUIT = XInternAtom(D, z!("WM_DELETE_WINDOW"), 0);
    XSetWMProtocols(D, WIN, &mut QUIT, 1);
    XSelectInput(D, WIN, 1 | 4 | 8 | 256 | 32768 | 131072);
    reset(Image::new(960, 540));
    XMapWindow(D, WIN);
    redraw();
    if argc > 1 {
        let p = *argv.add(1);
        if CStr::from_ptr(p.cast()).to_bytes().len() < 4096 && codec(p, false) {
            snprintf(PATH.as_mut_ptr(), 4096, z!("%s"), p);
        } else {
            error()
        }
        redraw();
    }

    loop {
        let mut e = [0usize; 24];
        XNextEvent(D, e.as_mut_ptr());
        let a = core::slice::from_raw_parts(e.as_ptr().cast::<i32>(), 48);
        match a[0] {
            2 => {
                let mods = a[20];
                let k = XLookupKeysym(e.as_mut_ptr(), 0);
                key(k, mods)
            }
            4..=6 => mouse(a[0], a[16], a[17], a[21]),
            12 if a[14] == 0 => redraw(),
            22 => {
                WW = a[14];
                WH = a[15];
                redraw()
            }
            33 if e[7] == QUIT => {
                if confirm() {
                    return 0;
                }
                redraw()
            }
            _ => (),
        }
        XFlush(D);
    }
}

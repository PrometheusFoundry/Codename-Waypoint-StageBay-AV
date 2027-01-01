use super::*;

#[test]
fn shrinks_bgra_to_rgba_and_checks_sizes() {
    // 2x1 picture: blue then red, BGRA.
    let data = [255, 0, 0, 7, 0, 0, 255, 9];
    let (w, h, out) = shrink(&data, 2, 1, 8, false).unwrap();
    assert_eq!((w, h), (2, 1));
    assert_eq!(out, [0, 0, 255, 7, 255, 0, 0, 9]);
    assert_eq!(shrink(&data, 2, 1, 8, true).unwrap().2[3], 255);
    assert!(shrink(&data, 3, 1, 12, false).is_none());
    assert!(shrink(&data, 2, 2, 8, false).is_none());
    let big = vec![0u8; 1920 * 1080 * 4];
    let (w, h, _) = shrink(&big, 1920, 1080, 1920 * 4, true).unwrap();
    assert_eq!((w, h), (480, 270));
}

#[test]
fn records_round_trip_and_oversize_is_refused() {
    let mut buf = Vec::new();
    record(&mut buf, REC_ERROR, b"non").unwrap();
    let (k, p) = read_record(&mut buf.as_slice()).unwrap();
    let mut st = NdiPreviewDto::default();
    apply(&mut st, k, &p);
    assert_eq!(st.error.as_deref(), Some("non"));
    let huge = [1u8, 0xFF, 0xFF, 0xFF, 0x7F];
    assert!(read_record(&mut huge.as_slice()).is_none());
    apply(&mut st, REC_FRAME, &[0; 5]);
    assert_eq!(st.frames, 0);
}

/// A stand-in for the NDI library, compiled here. It proves loading, calling
/// and the frame path; it says nothing about the real library's layouts.
#[cfg(target_os = "linux")]
#[test]
fn helper_reads_frames_from_a_stand_in_library() {
    let dir = std::env::temp_dir().join(format!("stagebay-ndi-fake-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let c = dir.join("fake.c");
    let so = dir.join("libndi.so.6");
    std::fs::write(
        &c,
        r#"
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>
typedef struct { const char *name, *url; } source_t;
typedef struct { source_t source; int color, bandwidth; bool fields; const char *recv; } create_t;
typedef struct { int xres, yres; uint32_t fourcc; int rn, rd; float aspect; int format;
  int64_t timecode; uint8_t *data; int stride; const char *meta; int64_t timestamp; } video_t;
typedef struct { int rate, channels, samples; int64_t timecode; uint32_t fourcc; uint8_t *data;
  int stride; const char *meta; int64_t timestamp; } audio_t;
static uint8_t px[64*36*4];
static float pcm[2][480];
static int turn;
static int ok;
bool NDIlib_initialize(void) { return true; }
void NDIlib_destroy(void) {}
void *NDIlib_recv_create_v3(const create_t *c) {
  ok = !strcmp(c->source.name, "HOST (Cam)") && !strcmp(c->source.url, "10.0.0.7:5961") && c->bandwidth == 0;
  return &ok;
}
void NDIlib_recv_destroy(void *r) { (void)r; }
void NDIlib_recv_free_audio_v3(void *r, const audio_t *a) { (void)r; (void)a; }
int NDIlib_recv_capture_v3(void *r, video_t *v, audio_t *a, void *m, uint32_t ms) {
  if (!ok) return 0;
  usleep(50000);
  if (turn++ % 2 == 0) {
    for (int i = 0; i < 480; i++) { pcm[0][i] = i % 2 ? 1.0f : -1.0f; pcm[1][i] = 0.0f; }
    a->rate = 48000; a->channels = 2; a->samples = 480; memcpy(&a->fourcc, "FLTp", 4);
    a->data = (uint8_t *)pcm; a->stride = sizeof pcm[0]; return 2;
  }
  memset(px, 200, sizeof px);
  v->xres = 64; v->yres = 36; memcpy(&v->fourcc, "BGRX", 4); v->rn = 30000; v->rd = 1001;
  v->data = px; v->stride = 64*4; return 1;
}
void NDIlib_recv_free_video_v2(void *r, const video_t *v) { (void)r; (void)v; }
"#,
    )
    .unwrap();
    let built = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .arg(&so)
        .arg(&c)
        .status();
    assert!(built.is_ok_and(|s| s.success()), "a C compiler is needed");

    let mut out = Vec::new();
    let calls = std::cell::Cell::new(0);
    run_helper(&so, "HOST (Cam)", "10.0.0.7:5961", &mut out, &|| {
        calls.set(calls.get() + 1);
        calls.get() > 12
    })
    .unwrap();
    let mut st = NdiPreviewDto::default();
    let mut r = out.as_slice();
    while let Some((kind, payload)) = read_record(&mut r) {
        apply(&mut st, kind, &payload);
    }
    assert!(st.frames > 0);
    assert_eq!((st.sample_rate, st.channels), (48000, 2));
    assert_eq!(st.levels_dbfs, [-20.0, -90.0]);
    assert_eq!((st.width, st.height), (64, 36));
    assert_eq!((st.rate_num, st.rate_den), (30000, 1001));
    assert!(!st.alpha);
    assert!(!st.png_base64.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_library_is_an_error_not_a_crash() {
    let mut out = Vec::new();
    let e = run_helper(
        Path::new("/nonexistent/libndi"),
        "a",
        "b",
        &mut out,
        &|| true,
    );
    assert!(e.unwrap_err().contains("NDI"));
}

#[test]
fn levels_use_the_smpte_reference() {
    assert_eq!(dbfs(1.0), -20.0);
    assert_eq!(dbfs(10.0), 0.0);
    assert_eq!(dbfs(0.0), SILENCE_DBFS);
}

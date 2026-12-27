use std::sync::{Arc, Mutex, OnceLock};

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;

static GST_INIT: OnceLock<Result<(), String>> = OnceLock::new();

pub fn init_media() -> Result<(), String> {
    GST_INIT
        .get_or_init(|| {
            // If bundled GStreamer plugins live beside the binary, register them first.
            if let Ok(exe) = std::env::current_exe()
                && let Some(dir) = exe.parent()
            {
                let bundled_gst = dir.join("gstreamer-1.0");
                let lib_gst = dir.join("lib").join("gstreamer-1.0");
                for candidate in [bundled_gst, lib_gst] {
                    if candidate.is_dir() {
                        let existing = std::env::var("GST_PLUGIN_PATH").unwrap_or_default();
                        let next = if existing.is_empty() {
                            candidate.to_string_lossy().to_string()
                        } else {
                            format!("{}:{existing}", candidate.to_string_lossy())
                        };
                        unsafe {
                            std::env::set_var("GST_PLUGIN_PATH", next);
                        }
                    }
                }
            }
            gst::init().map_err(|e| format!("GStreamer init failed: {e}"))
        })
        .clone()
}

#[derive(Debug, Clone, Default)]
pub struct MediaCodecSupport {
    pub h264: bool,
    pub h265: bool,
    pub vp8: bool,
    pub vp9: bool,
    pub av1: bool,
    pub aac: bool,
    pub opus: bool,
    pub mp3: bool,
    pub vorbis: bool,
    pub flac: bool,
    pub mp4: bool,
    pub webm_mkv: bool,
    pub hls: bool,
    pub dash: bool,
    pub mse: bool,
    pub webrtc: bool,
}

impl MediaCodecSupport {
    pub fn probe() -> Self {
        if init_media().is_err() {
            return Self::default();
        }
        let has_any = |names: &[&str]| names.iter().any(|n| gst::ElementFactory::find(n).is_some());
        Self {
            h264: has_any(&["avdec_h264", "openh264dec", "vah264dec", "nvh264dec"]),
            h265: has_any(&["avdec_h265", "libde265dec", "vah265dec"]),
            vp8: has_any(&["vp8dec", "avdec_vp8"]),
            vp9: has_any(&["vp9dec", "avdec_vp9"]),
            av1: has_any(&["dav1ddec", "av1dec", "avdec_av1"]),
            aac: has_any(&["avdec_aac", "faad", "fdkaacdec"]),
            opus: has_any(&["opusdec", "avdec_opus"]),
            mp3: has_any(&["mpg123audiodec", "avdec_mp3", "mad"]),
            vorbis: has_any(&["vorbisdec", "avdec_vorbis"]),
            flac: has_any(&["flacdec", "avdec_flac"]),
            mp4: has_any(&["qtdemux"]),
            webm_mkv: has_any(&["matroskademux"]),
            hls: has_any(&["hlsdemux"]),
            dash: has_any(&["dashdemux"]),
            mse: has_any(&["appsrc"]) && has_any(&["decodebin"]),
            webrtc: has_any(&["webrtcbin"]),
        }
    }

    pub fn can_play_type(&self, mime_spec: &str) -> &'static str {
        let lower = mime_spec.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return "";
        }
        let has_codecs = lower.contains("codecs=");
        if lower.contains("video/mp4") || lower.contains("application/mp4") {
            if !self.mp4 {
                return "";
            }
            if has_codecs {
                let want_h264 = lower.contains("avc1") || lower.contains("h264");
                let want_h265 = lower.contains("hev1") || lower.contains("hvc1");
                let want_av1 = lower.contains("av01");
                let want_aac = lower.contains("mp4a");
                let ok = (!want_h264 || self.h264)
                    && (!want_h265 || self.h265)
                    && (!want_av1 || self.av1)
                    && (!want_aac || self.aac);
                return if ok { "probably" } else { "" };
            }
            return "maybe";
        }
        if lower.contains("video/webm") || lower.contains("audio/webm") {
            if !self.webm_mkv {
                return "";
            }
            if has_codecs {
                let want_vp8 = lower.contains("vp8");
                let want_vp9 = lower.contains("vp9") || lower.contains("vp09");
                let want_av1 = lower.contains("av01");
                let want_opus = lower.contains("opus");
                let want_vorbis = lower.contains("vorbis");
                let ok = (!want_vp8 || self.vp8)
                    && (!want_vp9 || self.vp9)
                    && (!want_av1 || self.av1)
                    && (!want_opus || self.opus)
                    && (!want_vorbis || self.vorbis);
                return if ok { "probably" } else { "" };
            }
            return "maybe";
        }
        if lower.contains("audio/mpeg") || lower.contains("audio/mp3") {
            return if self.mp3 { "probably" } else { "" };
        }
        if lower.contains("audio/ogg") {
            return if self.vorbis || self.opus { "maybe" } else { "" };
        }
        if lower.contains("audio/flac") {
            return if self.flac { "probably" } else { "" };
        }
        if lower.contains("application/vnd.apple.mpegurl") || lower.contains("application/x-mpegurl")
        {
            return if self.hls { "probably" } else { "" };
        }
        if lower.contains("application/dash+xml") {
            return if self.dash { "probably" } else { "" };
        }
        ""
    }

    pub fn summary(&self) -> String {
        let flag = |name: &str, ok: bool| if ok { format!("{name}:yes") } else { format!("{name}:no") };
        [
            flag("H.264", self.h264),
            flag("H.265", self.h265),
            flag("VP8", self.vp8),
            flag("VP9", self.vp9),
            flag("AV1", self.av1),
            flag("AAC", self.aac),
            flag("Opus", self.opus),
            flag("MP3", self.mp3),
            flag("MP4", self.mp4),
            flag("WebM", self.webm_mkv),
            flag("MSE", self.mse),
            flag("WebRTC", self.webrtc),
        ]
        .join(" | ")
    }
}

#[derive(Debug, Clone)]
pub struct VideoFrameRgba {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct MediaPlayer {
    pipeline: gst::Pipeline,
    playbin: Option<gst::Element>,
    mse_src: Option<gst_app::AppSrc>,
    latest_frame: Arc<Mutex<Option<VideoFrameRgba>>>,
    playing: bool,
    muted: bool,
    volume: f64,
    last_error: Option<String>,
}

impl MediaPlayer {
    pub fn open_uri(uri: &str, autoplay: bool, muted: bool) -> Result<Self, String> {
        init_media()?;
        let pipeline = gst::Pipeline::new();
        let playbin = gst::ElementFactory::make("playbin")
            .property("uri", uri)
            .build()
            .map_err(|e| format!("Failed to create playbin: {e}"))?;

        let (video_sink, appsink) = build_rgba_appsink()?;
        playbin.set_property("video-sink", &video_sink);

        if muted {
            if let Ok(fakesink) = gst::ElementFactory::make("fakesink").build() {
                playbin.set_property("audio-sink", &fakesink);
            }
        } else if let Ok(audiosink) = gst::ElementFactory::make("autoaudiosink").build() {
            playbin.set_property("audio-sink", &audiosink);
        } else if let Ok(fakesink) = gst::ElementFactory::make("fakesink").build() {
            playbin.set_property("audio-sink", &fakesink);
        }

        pipeline
            .add(&playbin)
            .map_err(|e| format!("Failed adding playbin to pipeline: {e}"))?;

        let latest_frame = Arc::new(Mutex::new(None));
        attach_appsink_callback(&appsink, latest_frame.clone());

        let state = if autoplay {
            gst::State::Playing
        } else {
            gst::State::Paused
        };
        let _ = pipeline.set_state(state);

        Ok(Self {
            pipeline,
            playbin: Some(playbin),
            mse_src: None,
            latest_frame,
            playing: autoplay,
            muted,
            volume: if muted { 0.0 } else { 1.0 },
            last_error: None,
        })
    }

    /// Create an MSE-compatible GStreamer `appsrc -> decodebin -> videoconvert -> appsink` pipeline.
    pub fn open_mse_appsrc() -> Result<Self, String> {
        init_media()?;
        let pipeline = gst::Pipeline::new();
        let src_elem = gst::ElementFactory::make("appsrc")
            .name("mse_src")
            .build()
            .map_err(|e| format!("Failed creating appsrc: {e}"))?;
        let mse_src = src_elem
            .clone()
            .downcast::<gst_app::AppSrc>()
            .map_err(|_| "mse_src is not an AppSrc".to_string())?;
        mse_src.set_property("is-live", true);

        let decodebin = gst::ElementFactory::make("decodebin")
            .build()
            .map_err(|e| format!("Failed creating decodebin: {e}"))?;
        let (video_sink, appsink) = build_rgba_appsink()?;

        pipeline
            .add_many([&src_elem, &decodebin, video_sink.upcast_ref()])
            .map_err(|e| format!("Failed building MSE pipeline: {e}"))?;
        src_elem
            .link(&decodebin)
            .map_err(|e| format!("Failed linking appsrc -> decodebin: {e}"))?;

        let vs_weak = video_sink.downgrade();
        decodebin.connect_pad_added(move |_dbin, pad| {
            let Some(vs) = vs_weak.upgrade() else {
                return;
            };
            if let Some(sink_pad) = vs.static_pad("sink")
                && !sink_pad.is_linked()
            {
                let _ = pad.link(&sink_pad);
            }
        });

        let latest_frame = Arc::new(Mutex::new(None));
        attach_appsink_callback(&appsink, latest_frame.clone());
        let _ = pipeline.set_state(gst::State::Playing);

        Ok(Self {
            pipeline,
            playbin: None,
            mse_src: Some(mse_src),
            latest_frame,
            playing: true,
            muted: false,
            volume: 1.0,
            last_error: None,
        })
    }

    pub fn push_mse_bytes(&self, bytes: &[u8]) -> Result<(), String> {
        let Some(ref src) = self.mse_src else {
            return Err("Not an MSE pipeline".to_string());
        };
        let mut buf = gst::Buffer::with_size(bytes.len())
            .map_err(|e| format!("Buffer alloc failed: {e}"))?;
        {
            let map = buf.get_mut().ok_or("Buffer not writable")?;
            let mut slice = map.map_writable().map_err(|e| e.to_string())?;
            slice.copy_from_slice(bytes);
        }
        src.push_buffer(buf)
            .map(|_| ())
            .map_err(|e| format!("AppSrc push failed: {e:?}"))
    }

    pub fn from_launch_pipeline(pipeline_desc: &str) -> Result<Self, String> {
        init_media()?;
        let elem = gst::parse::launch(pipeline_desc)
            .map_err(|e| format!("Failed parsing GStreamer pipeline: {e}"))?;
        let pipeline = elem
            .downcast::<gst::Pipeline>()
            .map_err(|_| "Launched element is not a gst::Pipeline".to_string())?;
        let sink_elem = pipeline
            .by_name("borgorsink")
            .ok_or_else(|| "Pipeline must contain an appsink named 'borgorsink'".to_string())?;
        let appsink = sink_elem
            .downcast::<gst_app::AppSink>()
            .map_err(|_| "Element 'borgorsink' is not an AppSink".to_string())?;

        let latest_frame = Arc::new(Mutex::new(None));
        attach_appsink_callback(&appsink, latest_frame.clone());
        pipeline
            .set_state(gst::State::Playing)
            .map_err(|e| format!("Failed starting pipeline: {e}"))?;

        Ok(Self {
            pipeline,
            playbin: None,
            mse_src: None,
            latest_frame,
            playing: true,
            muted: false,
            volume: 1.0,
            last_error: None,
        })
    }

    pub fn play(&mut self) {
        self.playing = true;
        let _ = self.pipeline.set_state(gst::State::Playing);
    }

    pub fn pause(&mut self) {
        self.playing = false;
        let _ = self.pipeline.set_state(gst::State::Paused);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(ref pb) = self.playbin {
            pb.set_property("mute", muted);
        }
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn set_volume(&mut self, vol: f64) {
        self.volume = vol.clamp(0.0, 2.0);
        if let Some(ref pb) = self.playbin {
            pb.set_property("volume", self.volume);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn seek_seconds(&self, secs: f64) {
        let pos = gst::ClockTime::from_nseconds((secs.max(0.0) * 1e9) as u64);
        let _ = self.pipeline.seek_simple(
            gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
            pos,
        );
    }

    pub fn position_and_duration(&self) -> (f64, f64) {
        let pos = self
            .pipeline
            .query_position::<gst::ClockTime>()
            .map(|t| t.nseconds() as f64 / 1e9)
            .unwrap_or(0.0);
        let dur = self
            .pipeline
            .query_duration::<gst::ClockTime>()
            .map(|t| t.nseconds() as f64 / 1e9)
            .unwrap_or(0.0);
        (pos, dur)
    }

    pub fn poll_events(&mut self) -> Option<VideoFrameRgba> {
        if let Some(bus) = self.pipeline.bus() {
            while let Some(msg) = bus.pop() {
                match msg.view() {
                    gst::MessageView::Error(err) => {
                        self.last_error = Some(err.error().to_string());
                        self.playing = false;
                    }
                    gst::MessageView::Eos(_) => {
                        self.playing = false;
                    }
                    _ => {}
                }
            }
        }
        self.latest_frame.lock().ok().and_then(|mut g| g.take())
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

impl Drop for MediaPlayer {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

fn build_rgba_appsink() -> Result<(gst::Bin, gst_app::AppSink), String> {
    let bin = gst::Bin::new();
    let convert = gst::ElementFactory::make("videoconvert")
        .build()
        .map_err(|e| format!("Failed creating videoconvert: {e}"))?;
    let caps = gst_video::VideoCapsBuilder::new()
        .format(gst_video::VideoFormat::Rgba)
        .build();
    let appsink = gst_app::AppSink::builder()
        .caps(&caps)
        .max_buffers(2)
        .drop(true)
        .sync(true)
        .build();

    bin.add_many([&convert, appsink.upcast_ref()])
        .map_err(|e| format!("Failed building video bin: {e}"))?;
    convert
        .link(&appsink)
        .map_err(|e| format!("Failed linking videoconvert -> appsink: {e}"))?;
    let pad = convert
        .static_pad("sink")
        .ok_or_else(|| "videoconvert missing sink pad".to_string())?;
    let ghost = gst::GhostPad::with_target(&pad)
        .map_err(|e| format!("Failed creating ghost pad: {e}"))?;
    bin.add_pad(&ghost)
        .map_err(|e| format!("Failed adding ghost pad: {e}"))?;

    Ok((bin, appsink))
}

fn attach_appsink_callback(
    appsink: &gst_app::AppSink,
    target: Arc<Mutex<Option<VideoFrameRgba>>>,
) {
    appsink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                let caps = sample.caps().ok_or(gst::FlowError::Error)?;
                let info =
                    gst_video::VideoInfo::from_caps(caps).map_err(|_| gst::FlowError::Error)?;
                let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
                let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info)
                    .map_err(|_| gst::FlowError::Error)?;

                let w = frame.width();
                let h = frame.height();
                let stride = frame.plane_stride()[0] as usize;
                let data = frame.plane_data(0).map_err(|_| gst::FlowError::Error)?;
                let row_bytes = (w as usize) * 4;
                let mut rgba = Vec::with_capacity(row_bytes * h as usize);
                for y in 0..h as usize {
                    let start = y * stride;
                    let end = start + row_bytes;
                    if end <= data.len() {
                        rgba.extend_from_slice(&data[start..end]);
                    }
                }
                if let Ok(mut guard) = target.lock() {
                    *guard = Some(VideoFrameRgba {
                        width: w,
                        height: h,
                        rgba,
                    });
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_codecs_and_decodes_rgba_video_frame() {
        let support = MediaCodecSupport::probe();
        assert!(support.h264 || support.vp8 || support.vp9 || support.mp4 || support.webm_mkv);
        assert_eq!(support.can_play_type("video/mp4; codecs=\"avc1.42E01E\""), "probably");

        let mut player = MediaPlayer::from_launch_pipeline(
            "videotestsrc num-buffers=5 pattern=smpte ! video/x-raw,format=RGBA,width=64,height=48 ! appsink name=borgorsink",
        )
        .expect("gstreamer pipeline launched");

        let mut got = None;
        for _ in 0..40 {
            if let Some(frame) = player.poll_events() {
                got = Some(frame);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let frame = got.expect("decoded RGBA frame from GStreamer pipeline");
        assert_eq!(frame.width, 64);
        assert_eq!(frame.height, 48);
        assert_eq!(frame.rgba.len(), 64 * 48 * 4);

        player.set_muted(true);
        assert!(player.is_muted());
        player.set_volume(0.5);
        assert!(support.mse);
        let mse_player = MediaPlayer::open_mse_appsrc().expect("MSE appsrc pipeline");
        mse_player.push_mse_bytes(&[0u8; 64]).expect("MSE buffer push succeeds");
    }
}

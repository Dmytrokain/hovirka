//! What the computer plays, as it's played: every program but this one where the system can tell them apart.
//!
//! cpal records an output device that is opened for input: a loopback on Windows, a tap on macOS. On Linux it's the
//! "monitor" that PulseAudio and PipeWire have for each output. This app's own sounds are recorded too.

use cpal::traits::{DeviceTrait, HostTrait};

use crate::audio;
use crate::tr::tr;

/// The way to the system's output.
#[derive(Default)]
pub struct Computer {
    /// A connection to the sound server, kept, as it's asked every other second.
    #[cfg(target_os = "linux")]
    server: Option<cpal::Host>,
}

impl Computer {
    /// Which output the system plays on now; another one needs a new stream.
    pub fn id(&mut self) -> Option<String> {
        let id = self.output().ok().and_then(|d| d.id().ok());
        // The server may have been restarted: then the old connection is no good.
        #[cfg(target_os = "linux")]
        if id.is_none() {
            self.server = None;
        }
        id.map(|i| i.to_string())
    }

    /// Starts listening to what is played: `heard` gets it as one channel at the rate that is returned. Nothing comes
    /// while nothing plays, at least on Windows.
    pub fn open(
        &mut self,
        mut heard: impl FnMut(&[f32], u32) + Send + 'static,
        failed: impl FnMut(cpal::Error) + Send + 'static,
    ) -> Result<(cpal::Stream, u32), String> {
        let (dev, cfg, format) = self.source()?;
        let rate = cfg.sample_rate;
        audio::listen_with(&dev, cfg, format, move |x| heard(x, rate), failed).map(|s| (s, rate))
    }

    #[cfg(not(target_os = "linux"))]
    fn output(&mut self) -> Result<cpal::Device, String> {
        cpal::default_host().default_output_device().ok_or_else(|| tr("none found").to_string())
    }

    #[cfg(not(target_os = "linux"))]
    fn source(&mut self) -> Result<(cpal::Device, cpal::StreamConfig, cpal::SampleFormat), String> {
        let dev = self.output()?;
        // cpal would record the microphone of such a device instead, without a word.
        #[cfg(target_os = "macos")]
        if dev.supports_input() {
            return Err(tr("This output also has a microphone, and macOS would record that instead. Choose another output.").to_string());
        }
        let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
        Ok((dev, cfg.config(), cfg.sample_format()))
    }

    #[cfg(target_os = "linux")]
    fn server(&mut self) -> Result<&cpal::Host, String> {
        if self.server.is_none() {
            self.server = cpal::host_from_id(cpal::HostId::PulseAudio).ok();
        }
        self.server.as_ref().ok_or_else(|| tr("This needs PulseAudio or PipeWire").to_string())
    }

    #[cfg(target_os = "linux")]
    fn output(&mut self) -> Result<cpal::Device, String> {
        self.server()?.default_output_device().ok_or_else(|| tr("none found").to_string())
    }

    #[cfg(target_os = "linux")]
    fn source(&mut self) -> Result<(cpal::Device, cpal::StreamConfig, cpal::SampleFormat), String> {
        let output = self.output()?;
        let monitor = format!("{}.monitor", output.id().map_err(|e| e.to_string())?);
        let mut all = self.server()?.devices().map_err(|e| e.to_string())?;
        let dev = all.find(|d| d.id().is_ok_and(|i| i.to_string() == monitor)).ok_or_else(|| tr("none found").to_string())?;
        let mut cfg = dev.default_input_config().map_err(|e| e.to_string())?.config();
        // Left to itself, the server may hand over seconds at a time.
        cfg.buffer_size = cpal::BufferSize::Fixed(cfg.sample_rate / 50);
        // The server converts to whatever is asked for.
        Ok((dev, cfg, cpal::SampleFormat::F32))
    }
}

use serde::Deserialize;
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{AudioFormat, ImageFormat, ProbeSummary, VideoContainer};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    format: Option<FfprobeFormat>,
    #[serde(default)]
    streams: Vec<FfprobeStream>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    format_name: Option<String>,
    duration: Option<String>,
    size: Option<String>,
    bit_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    channels: Option<u32>,
    r_frame_rate: Option<String>,
}

pub struct FfprobeEngine;

impl FfprobeEngine {
    pub async fn probe_file(
        ffprobe_bin: &Path,
        media_path: &Path,
    ) -> Result<ProbeSummary, SocialDlError> {
        let filesize_bytes = std::fs::metadata(media_path).map(|m| m.len()).unwrap_or(0);
        if filesize_bytes == 0 {
            return Err(SocialDlError::EngineExecution {
                tool: "ffprobe".into(),
                reason: "Downloaded media file is 0 bytes".into(),
                retryable: true,
            });
        }

        let mut cmd = Command::new(ffprobe_bin);
        cmd.args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            "--",
        ])
        .arg(media_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let output = tokio::time::timeout(Duration::from_secs(20), cmd.output())
            .await
            .map_err(|_| SocialDlError::Timeout {
                component: "FFprobe Inspector".into(),
                seconds: 20,
            })??;

        if !output.status.success() {
            return Err(SocialDlError::EngineExecution {
                tool: "ffprobe".into(),
                reason: "Media container integrity verification failed".into(),
                retryable: false,
            });
        }

        let parsed: FfprobeOutput =
            serde_json::from_slice(&output.stdout).map_err(|e| SocialDlError::EngineExecution {
                tool: "ffprobe".into(),
                reason: format!("Invalid JSON from ffprobe: {e}"),
                retryable: false,
            })?;

        let mut width = None;
        let mut height = None;
        let mut vcodec = None;
        let mut acodec = None;
        let mut fps = None;
        let mut audio_channels = None;

        for stream in &parsed.streams {
            match stream.codec_type.as_deref() {
                Some("video") if vcodec.is_none() => {
                    vcodec = stream.codec_name.clone();
                    width = stream.width;
                    height = stream.height;
                    fps = stream.r_frame_rate.as_deref().and_then(parse_fraction);
                }
                Some("audio") if acodec.is_none() => {
                    acodec = stream.codec_name.clone();
                    audio_channels = stream.channels;
                }
                _ => {}
            }
        }

        let container_format = parsed.format.as_ref().and_then(|f| f.format_name.clone());
        let duration_seconds = parsed
            .format
            .as_ref()
            .and_then(|f| f.duration.as_deref())
            .and_then(|d| d.parse::<f64>().ok());
        let bitrate_bps = parsed
            .format
            .as_ref()
            .and_then(|f| f.bit_rate.as_deref())
            .and_then(|b| b.parse::<u64>().ok());
        let reported_size = parsed
            .format
            .as_ref()
            .and_then(|f| f.size.as_deref())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(filesize_bytes);

        Ok(ProbeSummary {
            container_format,
            duration_seconds,
            width,
            height,
            vcodec,
            acodec,
            fps,
            bitrate_bps,
            audio_channels,
            filesize_bytes: reported_size,
            integrity_verified: !parsed.streams.is_empty(),
        })
    }
}

pub struct FfmpegEngine;

impl FfmpegEngine {
    /// Losslessly remuxes a container without re-encoding (`-c copy`), preserving metadata.
    pub async fn lossless_remux(
        ffmpeg_bin: &Path,
        input: &Path,
        output: &Path,
        target: VideoContainer,
    ) -> Result<(), SocialDlError> {
        if target == VideoContainer::Original {
            return Ok(());
        }
        let mut cmd = Command::new(ffmpeg_bin);
        cmd.args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
        ])
        .arg(input)
        .args(["-map", "0", "-c", "copy", "-map_metadata", "0"])
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

        run_ffmpeg_command(cmd, 600).await
    }

    /// Converts an image explicitly requested by the user (never auto-converts when ImageFormat::Original).
    pub async fn convert_image(
        ffmpeg_bin: &Path,
        input: &Path,
        output: &Path,
        format: ImageFormat,
        preserve_metadata: bool,
    ) -> Result<(), SocialDlError> {
        if format == ImageFormat::Original {
            return Ok(());
        }
        let mut cmd = Command::new(ffmpeg_bin);
        cmd.args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
            .arg(input);
        if preserve_metadata {
            cmd.args(["-map_metadata", "0"]);
        } else {
            cmd.args(["-map_metadata", "-1"]);
        }
        cmd.arg(output)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        run_ffmpeg_command(cmd, 120).await
    }

    /// Extracts or converts audio track with optional target bitrate.
    pub async fn convert_audio(
        ffmpeg_bin: &Path,
        input: &Path,
        output: &Path,
        format: AudioFormat,
        bitrate_kbps: Option<u32>,
    ) -> Result<(), SocialDlError> {
        let mut cmd = Command::new(ffmpeg_bin);
        cmd.args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
            .arg(input)
            .arg("-vn");

        match format {
            AudioFormat::Original => {
                cmd.args(["-c:a", "copy"]);
            }
            AudioFormat::Mp3 => {
                cmd.args(["-c:a", "libmp3lame"]);
            }
            AudioFormat::M4a | AudioFormat::Aac => {
                cmd.args(["-c:a", "aac"]);
            }
            AudioFormat::Flac => {
                cmd.args(["-c:a", "flac"]);
            }
            AudioFormat::Wav => {
                cmd.args(["-c:a", "pcm_s16le"]);
            }
            AudioFormat::Opus => {
                cmd.args(["-c:a", "libopus"]);
            }
            AudioFormat::Ogg => {
                cmd.args(["-c:a", "libvorbis"]);
            }
        }

        if let Some(kbps) = bitrate_kbps
            && !matches!(
                format,
                AudioFormat::Original | AudioFormat::Flac | AudioFormat::Wav
            )
        {
            cmd.args(["-b:a", &format!("{}k", kbps.clamp(32, 512))]);
        }

        cmd.args(["-map_metadata", "0"])
            .arg(output)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        run_ffmpeg_command(cmd, 600).await
    }
}

async fn run_ffmpeg_command(mut cmd: Command, timeout_secs: u64) -> Result<(), SocialDlError> {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), cmd.output())
        .await
        .map_err(|_| SocialDlError::Timeout {
            component: "FFmpeg Processor".into(),
            seconds: timeout_secs,
        })??;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(SocialDlError::EngineExecution {
            tool: "ffmpeg".into(),
            reason: if stderr.is_empty() {
                "FFmpeg exited with error".into()
            } else {
                stderr
            },
            retryable: false,
        });
    }
    Ok(())
}

fn parse_fraction(raw: &str) -> Option<f64> {
    if let Some((num, den)) = raw.split_once('/') {
        let n = num.parse::<f64>().ok()?;
        let d = den.parse::<f64>().ok()?;
        if d > 0.0 {
            return Some((n / d * 100.0).round() / 100.0);
        }
    }
    raw.parse::<f64>().ok()
}

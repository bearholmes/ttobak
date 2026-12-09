pub mod cohere;
pub mod downloader;
pub mod prompt;
pub mod vad;
pub mod whisper;

use anyhow::{anyhow, Result};
use cohere::CohereEngine;
use downloader::ModelFiles;
use prompt::PromptTokenizer;
use tracing::info;
use vad::SpeechActivityTrimmer;
use whisper::WhisperEngine;

/// Silero VAD v6 + Whisper large-v3-turbo (FP16 Metal) 통합 온디바이스 파이프라인.
/// Cohere Transcribe 2 선택 시 VAD·프롬프트를 우회하고 CrispASR 엔진으로 추론합니다.
pub struct SttPipeline {
    /// Whisper 경로에서만 로드합니다 (Cohere는 자체 청킹을 사용).
    pub vad: Option<SpeechActivityTrimmer>,
    pub whisper: Option<WhisperEngine>,
    pub cohere: Option<CohereEngine>,
    pub tokenizer: PromptTokenizer,
}

#[derive(Debug, Clone)]
pub struct TranscriptionOutcome {
    pub transcript: String,
    pub speech_segments: usize,
    pub trimmed_duration_secs: f64,
}

impl SttPipeline {
    pub fn load(files: &ModelFiles) -> Result<Self> {
        let tokenizer = PromptTokenizer::from_file_optional(&files.tokenizer_json);
        let (vad, whisper, cohere) = if files.variant.is_cohere_transcribe() {
            (None, None, Some(CohereEngine::load(&files.model_bin)?))
        } else {
            (
                Some(SpeechActivityTrimmer::load(&files.silero_onnx)?),
                Some(WhisperEngine::load(&files.model_bin)?),
                None,
            )
        };
        Ok(Self {
            vad,
            whisper,
            cohere,
            tokenizer,
        })
    }

    /// 16kHz 모노 PCM 입력에 대해 무음 트리밍 → 2-Tier 프롬프트 생성 → Metal GPU Whisper 디코딩을 수행합니다.
    /// Cohere 선택 시에는 VAD 트리밍과 프롬프트를 모두 우회하고 원본 오디오를 그대로 추론합니다.
    pub fn transcribe_samples(
        &self,
        samples_16k: &[f32],
        raw_keywords: &str,
    ) -> Result<TranscriptionOutcome> {
        if let Some(cohere) = &self.cohere {
            let transcript = cohere.transcribe(samples_16k)?;
            return Ok(TranscriptionOutcome {
                transcript,
                speech_segments: 0,
                trimmed_duration_secs: samples_16k.len() as f64 / 16_000.0,
            });
        }

        let vad = self
            .vad
            .as_ref()
            .ok_or_else(|| anyhow!("Silero VAD가 로드되지 않았습니다"))?;
        let vad_res = vad.trim(samples_16k)?;
        if vad_res.trimmed_samples.is_empty() {
            info!("Silero VAD 판정: 발화 구간 없음 (무음 입력 조기 종료)");
            return Ok(TranscriptionOutcome {
                transcript: String::new(),
                speech_segments: 0,
                trimmed_duration_secs: 0.0,
            });
        }

        let trimmed_duration_secs = vad_res.trimmed_samples.len() as f64 / 16_000.0;
        let prompts = self.tokenizer.build_prompts(raw_keywords);
        let whisper = self
            .whisper
            .as_ref()
            .ok_or_else(|| anyhow!("Whisper 엔진이 로드되지 않았습니다"))?;
        let transcript = whisper.transcribe(&vad_res.trimmed_samples, &prompts)?;

        Ok(TranscriptionOutcome {
            transcript,
            speech_segments: vad_res.segments.len(),
            trimmed_duration_secs,
        })
    }
}

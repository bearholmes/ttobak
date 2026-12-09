use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use std::path::Path;
use tracing::info;

/// Cohere Transcribe 2 GGUF 추론 엔진 (CrispASR `cohere_v2` 백엔드, Metal 가속).
///
/// Whisper와 달리 초기 프롬프트(용어 사전)를 받지 않으며, 긴 오디오는 모델이
/// 35초 단위로 자체 청킹합니다. 따라서 VAD 트리밍 없이 원본 샘플을 그대로 넘깁니다.
pub struct CohereEngine {
    session: Mutex<crispasr::Session>,
}

impl CohereEngine {
    pub fn load(model_path: &Path) -> Result<Self> {
        let model_path_str = model_path
            .to_str()
            .ok_or_else(|| anyhow!("모델 경로가 유효한 UTF-8이 아닙니다: {:?}", model_path))?;

        let n_threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .clamp(2, 8) as i32;

        let session = crispasr::Session::open_with_backend(model_path_str, "cohere_v2", n_threads)
            .map_err(|e| anyhow!("Cohere Transcribe 모델 열기 실패: {e}"))?;

        info!(
            "Cohere Transcribe 2 (CrispASR cohere_v2, Metal, CPU threads={}) 로드 완료",
            n_threads
        );

        Ok(Self {
            session: Mutex::new(session),
        })
    }

    /// 16kHz 모노 샘플을 한국어로 강제 지정해 추론합니다.
    /// 영어 단독 발화도 한국어 지정 상태에서 정상 인식됨을 확인했습니다.
    pub fn transcribe(&self, samples_16k: &[f32]) -> Result<String> {
        if samples_16k.is_empty() {
            return Ok(String::new());
        }
        let session = self.session.lock();
        let segments = session
            .transcribe_chunked_with_language(samples_16k, 0, 0, Some("ko"))
            .map_err(|e| anyhow!("Cohere Transcribe 추론 실패: {e}"))?;
        let parts: Vec<&str> = segments
            .iter()
            .map(|s| s.text.trim())
            .filter(|t| !t.is_empty())
            .collect();
        Ok(parts.join(" "))
    }
}

//! Cohere Transcribe 2 GGUF 로컬 통합 테스트.
//! 모델 파일이 있는 환경에서만 실행됩니다:
//!   TTOBAK_TEST_COHERE_MODEL=/path/to/cohere-transcribe-2-nano-q8_0.gguf \
//!   TTOBAK_TEST_COHERE_WAV=/path/to/16k-mono.wav \
//!   TTOBAK_TEST_COHERE_EXPECT=기대_부분문자열 \
//!   cargo test -p ttobak-stt --test cohere_local -- --nocapture
use std::path::PathBuf;
use ttobak_core::ModelVariant;
use ttobak_stt::downloader::ModelFiles;
use ttobak_stt::SttPipeline;

#[test]
fn cohere_transcribe_local_gguf() {
    let Ok(model_path) = std::env::var("TTOBAK_TEST_COHERE_MODEL") else {
        eprintln!("TTOBAK_TEST_COHERE_MODEL 미설정 — 건너뜁니다");
        return;
    };
    let Ok(wav_path) = std::env::var("TTOBAK_TEST_COHERE_WAV") else {
        eprintln!("TTOBAK_TEST_COHERE_WAV 미설정 — 건너뜁니다");
        return;
    };

    let mut reader = hound::WavReader::open(&wav_path).expect("WAV 열기 실패");
    assert_eq!(reader.spec().sample_rate, 16000, "16kHz WAV가 필요합니다");
    assert_eq!(reader.spec().channels, 1, "모노 WAV가 필요합니다");
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|s| s.expect("WAV 샘플 읽기 실패") as f32 / 32768.0)
        .collect();

    let files = ModelFiles {
        variant: ModelVariant::CohereTranscribe2NanoQ8_0,
        model_bin: PathBuf::from(&model_path),
        silero_onnx: PathBuf::from("unused.onnx"),
        tokenizer_json: PathBuf::from("unused.json"),
    };
    let pipeline = SttPipeline::load(&files).expect("Cohere 파이프라인 로드 실패");
    let outcome = pipeline
        .transcribe_samples(&samples, "무시되어야 하는 키워드")
        .expect("Cohere 추론 실패");
    eprintln!("transcript: {}", outcome.transcript);
    assert!(!outcome.transcript.trim().is_empty());

    if let Ok(expect) = std::env::var("TTOBAK_TEST_COHERE_EXPECT") {
        assert!(
            outcome.transcript.contains(&expect),
            "기대 부분문자열 '{expect}'이(가) 결과에 없습니다: {}",
            outcome.transcript
        );
    }
}

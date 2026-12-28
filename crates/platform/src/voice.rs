//! One spoken sentence, written down by the speech recognition of Windows.
use windows::core::*;
use windows::Globalization::Language;
use windows::Media::SpeechRecognition::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Text(String),
    Silence,
    /// Speech recognition is switched off in the privacy settings.
    Off,
    /// No microphone, or it may not be used.
    Microphone,
    /// Windows cannot listen in this language.
    Language,
    Failed(String),
}

/// The privacy policy for speech was not accepted.
const PRIVACY: HRESULT = HRESULT(0x80045509_u32 as i32);
const DENIED: HRESULT = HRESULT(0x80070005_u32 as i32);
const NO_CAPTURE: HRESULT = HRESULT(0xC00DABE0_u32 as i32);

/// Waits until a sentence is over or nobody has said anything. Call it on its own thread.
pub fn listen() -> Heard {
    match once() {
        Ok(h) => h,
        Err(e) if e.code() == PRIVACY => Heard::Off,
        Err(e) if e.code() == DENIED || e.code() == NO_CAPTURE => Heard::Microphone,
        Err(e) => Heard::Failed(format!("{:08X}", e.code().0 as u32)),
    }
}
fn once() -> Result<Heard> {
    let wanted = Language::CreateLanguage(h!("pt-BR"))?;
    let known = SpeechRecognizer::SupportedTopicLanguages()?.into_iter().any(|l| l.LanguageTag().is_ok_and(|t| t.to_string_lossy().eq_ignore_ascii_case("pt-BR")));
    if !known {
        return Ok(Heard::Language);
    }
    let r = SpeechRecognizer::Create(&wanted)?;
    r.Constraints()?.Append(&SpeechRecognitionTopicConstraint::Create(SpeechRecognitionScenario::Dictation, h!("comando"))?)?;
    if r.CompileConstraintsAsync()?.join()?.Status()? != SpeechRecognitionResultStatus::Success {
        return Ok(Heard::Language);
    }
    let x = r.RecognizeAsync()?.join()?;
    let _ = r.Close();
    Ok(match x.Status()? {
        SpeechRecognitionResultStatus::Success => match x.Text()?.to_string_lossy() {
            t if t.trim().is_empty() => Heard::Silence,
            t => Heard::Text(t),
        },
        SpeechRecognitionResultStatus::TimeoutExceeded | SpeechRecognitionResultStatus::UserCanceled => Heard::Silence,
        SpeechRecognitionResultStatus::MicrophoneUnavailable => Heard::Microphone,
        s => Heard::Failed(format!("{}", s.0)),
    })
}

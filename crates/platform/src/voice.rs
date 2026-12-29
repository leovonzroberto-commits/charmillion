//! One spoken sentence, written down by the speech recognition of Windows.
use windows::core::*;
use windows::Globalization::Language;
use windows::Media::SpeechRecognition::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Text(String),
    /// It sounded a little like this.
    Unsure(String),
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

/// `way` 0 writes down anything, with the help of Microsoft's servers. 1 only knows `words`, but does so on this computer.
/// Waits until a sentence is over or nobody has said anything. Call it on its own thread.
pub fn listen(way: u8, words: &[String]) -> Heard {
    match once(way, words) {
        Ok(h) => h,
        Err(e) if e.code() == PRIVACY => Heard::Off,
        Err(e) if e.code() == DENIED || e.code() == NO_CAPTURE => Heard::Microphone,
        Err(e) => Heard::Failed(format!("{:08X}", e.code().0 as u32)),
    }
}
fn once(way: u8, words: &[String]) -> Result<Heard> {
    let wanted = Language::CreateLanguage(h!("pt-BR"))?;
    let list = if way == 0 { SpeechRecognizer::SupportedTopicLanguages()? } else { SpeechRecognizer::SupportedGrammarLanguages()? };
    let known = list.into_iter().any(|l| l.LanguageTag().is_ok_and(|t| t.to_string_lossy().eq_ignore_ascii_case("pt-BR")));
    if !known {
        return Ok(Heard::Language);
    }
    let r = SpeechRecognizer::Create(&wanted)?;
    if way == 0 {
        r.Constraints()?.Append(&SpeechRecognitionTopicConstraint::Create(SpeechRecognitionScenario::Dictation, h!("comando"))?)?;
    } else {
        let words: Vec<HSTRING> = words.iter().map(HSTRING::from).collect();
        r.Constraints()?.Append(&SpeechRecognitionListConstraint::Create(&windows_collections::IIterable::<HSTRING>::from(words))?)?;
    }
    if r.CompileConstraintsAsync()?.join()?.Status()? != SpeechRecognitionResultStatus::Success {
        return Ok(Heard::Language);
    }
    // People think before they speak, and stop between words.
    let t = r.Timeouts()?;
    let span = |ms: i64| windows::Foundation::TimeSpan { Duration: ms * 10_000 };
    let _ = t.SetInitialSilenceTimeout(span(8_000));
    let _ = t.SetEndSilenceTimeout(span(900));
    let x = r.RecognizeAsync()?.join()?;
    let _ = r.Close();
    Ok(match x.Status()? {
        SpeechRecognitionResultStatus::Success => match x.Text()?.to_string_lossy() {
            // Too doubtful for Windows to say it by itself, but it does know what came closest.
            t if t.trim().is_empty() || x.Confidence()? == SpeechRecognitionConfidence::Rejected => {
                let near = x.GetAlternates(3)?.into_iter().filter_map(|a| a.Text().ok()).map(|t| t.to_string_lossy()).find(|t| !t.trim().is_empty());
                near.or(Some(t).filter(|t| !t.trim().is_empty())).map_or(Heard::Silence, Heard::Unsure)
            }
            t => Heard::Text(t),
        },
        SpeechRecognitionResultStatus::TimeoutExceeded | SpeechRecognitionResultStatus::UserCanceled => Heard::Silence,
        SpeechRecognitionResultStatus::MicrophoneUnavailable => Heard::Microphone,
        s => Heard::Failed(format!("{}", s.0)),
    })
}

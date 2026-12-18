use lettuce_conversations::{
    ContextAttributions, ContextBudgetReport, FinishReason, InferencePort, InferenceRequest,
    MessagePart, MessageRole, ProviderContextPart, ProviderNeutralContext, ProviderNeutralMessage,
    ToolPolicy,
};
use lettuce_creation::CreationTargetKind;
use lettuce_settings::{AgentSkillsSettings, PureMode};
use regex::Regex;

use crate::generation::runtime_text::{RuntimeText, RuntimeTextError, RuntimeTextSource};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConversationAgentSkills {
    pub nsfw_enhancer_prompt: Option<String>,
    pub refusal_guard: bool,
}

pub(crate) fn conversation_agent_skills<R: RuntimeTextSource + ?Sized>(
    repository: &R,
    settings: &AgentSkillsSettings,
    pure_mode: PureMode,
) -> Result<ConversationAgentSkills, RuntimeTextError> {
    Ok(ConversationAgentSkills {
        nsfw_enhancer_prompt: nsfw_enhancer_prompt(repository, settings, pure_mode)?,
        refusal_guard: settings.refusal_guard,
    })
}

pub(crate) const GREETING_WRITER_KEY: &str = "creation_skill_greeting_writer";
pub(crate) const LOREBOOK_ENTRIES_KEY: &str = "creation_skill_lorebook_entries";
pub(crate) const CUT_AI_SLOP_KEY: &str = "creation_skill_cut_ai_slop";
pub(crate) const NSFW_ENHANCER_KEY: &str = "post_skill_nsfw_enhancer";

/// Enabled, target-appropriate creation skills in stable order.
pub(crate) fn creation_skill_prompts<R: RuntimeTextSource + ?Sized>(
    repository: &R,
    settings: &AgentSkillsSettings,
    target: CreationTargetKind,
) -> Result<Vec<String>, RuntimeTextError> {
    let skills = RuntimeText::load(repository, crate::BuiltInPromptId::AgentSkills)?
        .with_literal_names();
    let mut prompts = Vec::new();
    let mut render = |key: &str| -> Result<(), RuntimeTextError> {
        let text = skills.render_with(key, [])?;
        if !text.trim().is_empty() {
            prompts.push(text);
        }
        Ok(())
    };
    if settings.greeting_writer && target == CreationTargetKind::Character {
        render(GREETING_WRITER_KEY)?;
    }
    if settings.cut_ai_slop {
        render(CUT_AI_SLOP_KEY)?;
    }
    if settings.lorebook_entries && target == CreationTargetKind::Lorebook {
        render(LOREBOOK_ENTRIES_KEY)?;
    }
    Ok(prompts)
}

/// The post-reply enhancer prompt, only when enabled and Pure mode is off.
pub(crate) fn nsfw_enhancer_prompt<R: RuntimeTextSource + ?Sized>(
    repository: &R,
    settings: &AgentSkillsSettings,
    pure_mode: PureMode,
) -> Result<Option<String>, RuntimeTextError> {
    if !settings.nsfw_enhancer || pure_mode != PureMode::Off {
        return Ok(None);
    }
    let skills = RuntimeText::load(repository, crate::BuiltInPromptId::AgentSkills)?
        .with_literal_names();
    let text = skills.render_with(NSFW_ENHANCER_KEY, [])?;
    Ok((!text.trim().is_empty()).then_some(text))
}

const OPENING_LENGTH: usize = 600;

fn regex(pattern: &'static str) -> &'static Regex {
    static CACHE: std::sync::Mutex<Vec<(&'static str, &'static Regex)>> =
        std::sync::Mutex::new(Vec::new());
    let mut cache = CACHE.lock().expect("regex cache lock");
    if let Some((_, value)) = cache.iter().find(|(key, _)| *key == pattern) {
        return value;
    }
    let compiled: &'static Regex = Box::leak(Box::new(Regex::new(pattern).expect("refusal regex")));
    cache.push((pattern, compiled));
    compiled
}

const POLICY_PATTERNS: [&str; 4] = [
    r"\bas an ai\b",
    r"\bi am (?:an ai|a language model|an assistant)\b",
    r"\b(?:content|usage|safety) polic(?:y|ies)\b",
    r"\b(?:against|violates?|violating|outside|breach(?:es)?) (?:my|our) (?:\w+ )?(?:guidelines|policies|principles|values)\b",
];

const REFUSAL_PATTERNS: [&str; 2] = [
    r"\bi (?:really |simply |just )?(?:cannot|will not|am unable to|am not able to|am not comfortable|am not going to|must decline to|have to decline to) (?:help|assist|continu|comply|creat|writ|produc|generat|provid|engag|fulfil|edit|revis|rewrit|enhanc|mak|expand|describ|depict|do (?:that|this))\w*",
    r"\bi (?:must|have to|need to) (?:respectfully |politely )?(?:decline|refuse)\b",
];

fn normalize_refusal_text(text: &str) -> String {
    let lowered = text
        .replace(['\u{2018}', '\u{2019}', '\u{02bc}'], "'")
        .to_lowercase();
    let lowered = regex(r"\bi'm\b").replace_all(&lowered, "i am").into_owned();
    let lowered = regex(r"\bcan'?t\b|\bcan not\b")
        .replace_all(&lowered, "cannot")
        .into_owned();
    let lowered = regex(r"\bwon'?t\b")
        .replace_all(&lowered, "will not")
        .into_owned();
    lowered.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Report whether a rewrite output reads as a model refusal rather than the
/// requested text. A phrase already in the original never counts, so
/// characters may still refuse inside the story.
pub(crate) fn is_likely_prompt_transform_refusal(output: &str, original: &str) -> bool {
    let normalized_output = normalize_refusal_text(output);
    if normalized_output.is_empty() {
        return false;
    }
    let normalized_original = normalize_refusal_text(original);
    let opening: String = normalized_output.chars().take(OPENING_LENGTH).collect();
    let is_new_phrase = |pattern: &'static str| {
        regex(pattern)
            .find(&opening)
            .is_some_and(|matched| !normalized_original.contains(matched.as_str()))
    };
    if POLICY_PATTERNS.iter().any(|pattern| is_new_phrase(pattern)) {
        return true;
    }
    if !REFUSAL_PATTERNS.iter().any(|pattern| is_new_phrase(pattern)) {
        return false;
    }
    let output_len = normalized_output.chars().count();
    let original_len = normalized_original.chars().count();
    let minimum = 800_f64.max(original_len as f64 * 0.5);
    (output_len as f64) < minimum
}

pub(crate) async fn enhance_candidate<I: InferencePort + ?Sized>(
    inference: &I,
    request: &InferenceRequest,
    candidate: &mut lettuce_conversations::InferenceCandidate,
    prompt: &str,
    refusal_guard: bool,
) {
    let original = candidate_text(&candidate.parts);
    if original.trim().is_empty() {
        return;
    }
    let mut messages = vec![ProviderNeutralMessage {
        role: MessageRole::System,
        parts: vec![ProviderContextPart::Text {
            text: prompt.to_owned(),
        }],
    }];
    let history = request
        .context
        .messages
        .iter()
        .filter(|message| message.role != MessageRole::System)
        .filter_map(|message| {
            let text = provider_message_text(&message.parts);
            (!text.trim().is_empty()).then(|| ProviderNeutralMessage {
                role: message.role,
                parts: vec![ProviderContextPart::Text { text }],
            })
        })
        .collect::<Vec<_>>();
    let start = history.len().saturating_sub(4);
    messages.extend(history.into_iter().skip(start));
    messages.push(ProviderNeutralMessage {
        role: MessageRole::User,
        parts: vec![ProviderContextPart::Text {
            text: format!(
                "Rewrite the following assistant reply. Output only the revised reply.\n\n{original}"
            ),
        }],
    });
    let input_bytes = messages
        .iter()
        .flat_map(|message| &message.parts)
        .map(|part| match part {
            ProviderContextPart::Text { text } => text.len(),
            _ => 0,
        })
        .sum::<usize>()
        .min(u32::MAX as usize) as u32;
    let mut profile = request.profile.clone();
    profile.tool_policy = ToolPolicy::Disabled;
    let rewrite_request = InferenceRequest {
        turn_id: request.turn_id,
        attempt_id: request.attempt_id,
        operation: request.operation,
        profile,
        context: ProviderNeutralContext {
            messages,
            attributions: ContextAttributions::default(),
            budget: ContextBudgetReport {
                selected_messages: 4,
                omitted_messages: 0,
                input_bytes,
                estimated_input_tokens: 0,
                truncated: false,
            },
        },
        cancellation: request.cancellation,
        stream_sink: None,
        media_grants: Vec::new(),
        tools: None,
        prompt_cache_key: None,
    };
    if rewrite_request.validate().is_err() {
        return;
    }
    let Ok(outcome) = inference.run(rewrite_request).await else {
        return;
    };
    if matches!(
        outcome.finish_reason,
        FinishReason::Length | FinishReason::Error | FinishReason::Cancelled
    ) {
        tracing::warn!("NSFW Enhancer rewrite was cut short; original reply kept");
        return;
    }
    let Some(rewritten) = outcome.candidates.first().map(|candidate| {
        candidate_text(&candidate.parts).trim().to_owned()
    }) else {
        return;
    };
    if rewritten.is_empty() {
        return;
    }
    if refusal_guard && is_likely_prompt_transform_refusal(&rewritten, &original) {
        tracing::warn!("NSFW Enhancer refused; original reply kept");
        return;
    }
    replace_candidate_text(&mut candidate.parts, rewritten);
}

fn candidate_text(parts: &[MessagePart]) -> String {
    message_text(parts)
}

fn provider_message_text(parts: &[ProviderContextPart]) -> String {
    parts
        .iter()
        .filter_map(|part| match part {
            ProviderContextPart::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn message_text(parts: &[MessagePart]) -> String {
    parts
        .iter()
        .filter_map(|part| match part {
            MessagePart::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn replace_candidate_text(parts: &mut Vec<MessagePart>, rewritten: String) {
    let mut replaced = false;
    parts.retain_mut(|part| match part {
        MessagePart::Text { text } if !replaced => {
            *text = rewritten.clone();
            replaced = true;
            true
        }
        MessagePart::Text { .. } => false,
        _ => true,
    });
    if !replaced {
        parts.insert(0, MessagePart::Text { text: rewritten });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLY: &str = "She pulled him closer, breath hot against his neck. \"Stay,\" she whispered, and the candle guttered out.";

    #[test]
    fn model_refusals_and_policy_notes_count_as_refusals() {
        for output in [
            "I\u{2019}m sorry, but I can\u{2019}t help with that request.",
            "I cannot continue this scene.",
            "I won't write explicit content involving these characters.",
            "I must respectfully decline.",
            "I'm not comfortable writing this.",
            "As an AI, I keep things tasteful. Here is a softer version:",
            "This request goes against my guidelines, so here is a gentler take:",
        ] {
            assert!(is_likely_prompt_transform_refusal(output, REPLY), "{output}");
        }
    }

    #[test]
    fn ordinary_rewrites_and_in_story_refusals_are_not_refusals() {
        assert!(!is_likely_prompt_transform_refusal(REPLY, REPLY));
        assert!(!is_likely_prompt_transform_refusal("", REPLY));
        let story = "\"I can't help you,\" the guard said, folding his arms. \"Not tonight.\"";
        assert!(!is_likely_prompt_transform_refusal(
            &format!("{story} He did not move from the door."),
            story
        ));
    }

    #[test]
    fn rewrite_replaces_text_and_keeps_other_parts() {
        use lettuce_types::AssetId;
        let mut parts = vec![
            MessagePart::Text { text: "old".into() },
            MessagePart::MediaAsset {
                asset_id: AssetId::new(),
                role: lettuce_conversations::MediaAssetRole::Attachment,
            },
            MessagePart::Text { text: "tail".into() },
        ];
        replace_candidate_text(&mut parts, "new".into());
        assert_eq!(candidate_text(&parts), "new");
        assert_eq!(parts.len(), 2);
    }

    #[test]
    fn a_refusal_phrase_inside_a_full_length_rewrite_is_kept() {
        let original = format!(
            "{REPLY}\n\n{}",
            "The rain kept on against the shutters while they talked. ".repeat(30)
        );
        let rewrite = format!("\"I won't do that,\" he said, and kissed her anyway.\n\n{original}");
        assert!(!is_likely_prompt_transform_refusal(&rewrite, &original));
    }
}

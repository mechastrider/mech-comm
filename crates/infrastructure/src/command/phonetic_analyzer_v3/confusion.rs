use std::collections::HashMap;

pub(super) struct SttConfusionPattern {
    pub(super) from: &'static [&'static str],
    pub(super) to: &'static [&'static str],
}

pub(super) struct ConfusionIndex {
    by_first_token: HashMap<&'static str, Vec<&'static SttConfusionPattern>>,
}

impl ConfusionIndex {
    pub(super) fn new(patterns: &'static [SttConfusionPattern]) -> Self {
        let mut by_first_token: HashMap<_, Vec<_>> = HashMap::new();
        for pattern in patterns {
            if let Some(&first) = pattern.from.first() {
                by_first_token.entry(first).or_default().push(pattern);
            }
        }
        Self { by_first_token }
    }

    pub(super) fn starting_with(&self, token: &str) -> &[&'static SttConfusionPattern] {
        self.by_first_token
            .get(token)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

pub(super) const STT_CONFUSION_PATTERNS: &[SttConfusionPattern] = &[
    SttConfusionPattern {
        from: &["ответ"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["он", "такой"],
        to: &["атакуй"],
    },
    SttConfusionPattern {
        from: &["кто-то"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["кто", "то"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "отка"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "от"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["что", "у", "меня"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["человек", "я"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["ответа", "такой"],
        to: &["отряд", "атакуй"],
    },
    SttConfusionPattern {
        from: &["отведа", "такой"],
        to: &["отряд", "атакуй"],
    },
    SttConfusionPattern {
        from: &["что", "или", "это", "такой"],
        to: &["чарли", "атакуй"],
    },
    SttConfusionPattern {
        from: &["что", "это", "такой"],
        to: &["чарли", "атакуй"],
    },
    SttConfusionPattern {
        from: &["что", "блядь", "такой"],
        to: &["чарли", "атакуй"],
    },
    SttConfusionPattern {
        from: &["черда", "такой"],
        to: &["чарли", "атакуй"],
    },
    SttConfusionPattern {
        from: &["давай", "такой"],
        to: &["браво", "атакуй"],
    },
    SttConfusionPattern {
        from: &["это", "такой"],
        to: &["отряд", "атакуй"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "отсе"],
        to: &["отряд", "все"],
    },
    SttConfusionPattern {
        from: &["а", "тогда", "ты", "такой"],
        to: &["отряд", "атакуй"],
    },
    SttConfusionPattern {
        from: &["альф"],
        to: &["альфа"],
    },
    SttConfusionPattern {
        from: &["анфа"],
        to: &["альфа"],
    },
    SttConfusionPattern {
        from: &["позависим"],
        to: &["займись", "им"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "это"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "дает"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["дает", "заменить"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["дает", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["отдает", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["а", "то", "я"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "то", "это"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["ответ", "а"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["ответ", "за"],
        to: &["отряд", "за"],
    },
    SttConfusionPattern {
        from: &["ответьте", "за"],
        to: &["отряд", "за"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "за"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "а", "кто"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "а", "то"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["брал"],
        to: &["браво"],
    },
    SttConfusionPattern {
        from: &["белла"],
        to: &["браво"],
    },
    SttConfusionPattern {
        from: &["бравый"],
        to: &["браво"],
    },
    SttConfusionPattern {
        from: &["червем", "за"],
        to: &["чарли", "за"],
    },
    SttConfusionPattern {
        from: &["чарля"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["чага"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["чарлизовись"],
        to: &["чарли", "займись"],
    },
    SttConfusionPattern {
        from: &["альфа", "альфа"],
        to: &["альфа"],
    },
    SttConfusionPattern {
        from: &["браво", "браво"],
        to: &["браво"],
    },
    SttConfusionPattern {
        from: &["чарли", "чарли"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["что", "или", "это"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["что", "это"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["что", "я"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["привет", "прекратить"],
        to: &["отряд", "прекратить"],
    },
    SttConfusionPattern {
        from: &["пытает", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["давят", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["отдавят", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["а", "тогда", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["а", "тогда", "звонил"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["матвет", "занят", "позицию"],
        to: &["отряд", "занять", "позицию"],
    },
    SttConfusionPattern {
        from: &["смотреться", "за"],
        to: &["отряд", "за"],
    },
    SttConfusionPattern {
        from: &["отрется", "за"],
        to: &["отряд", "за"],
    },
    SttConfusionPattern {
        from: &["сизомной"],
        to: &["все", "за", "мной"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "отсю"],
        to: &["отряд", "все"],
    },
    SttConfusionPattern {
        from: &["альфаноточку"],
        to: &["альфа", "на", "точку"],
    },
    SttConfusionPattern {
        from: &["альфазаймисем"],
        to: &["альфа", "займись", "им"],
    },
    SttConfusionPattern {
        from: &["браватакуй"],
        to: &["браво", "атакуй"],
    },
    SttConfusionPattern {
        from: &["альфатакуй"],
        to: &["альфа", "атакуй"],
    },
    SttConfusionPattern {
        from: &["альфатакой"],
        to: &["альфа", "атакуй"],
    },
    SttConfusionPattern {
        from: &["альша"],
        to: &["альфа"],
    },
    SttConfusionPattern {
        from: &["альфата", "конь"],
        to: &["альфа", "атакуй"],
    },
    SttConfusionPattern {
        from: &["чезанять"],
        to: &["чарли", "занять"],
    },
];

pub(super) const SLOT_SUBJECT_CONFUSION_PATTERNS: &[SttConfusionPattern] = &[
    SttConfusionPattern {
        from: &["это", "я"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["это", "яд"],
        to: &["отряд"],
    },
];

use mech_comm_application::dto::Language;

/// Confusion patterns are curated per language from real STT logs.
/// English starts empty and grows via the stt-confusion-analysis workflow.
pub(super) fn confusion_patterns(lang: Language) -> &'static [SttConfusionPattern] {
    match lang {
        Language::Ru => STT_CONFUSION_PATTERNS,
        Language::En => &[],
    }
}

pub(super) fn slot_subject_confusion_patterns(lang: Language) -> &'static [SttConfusionPattern] {
    match lang {
        Language::Ru => SLOT_SUBJECT_CONFUSION_PATTERNS,
        Language::En => &[],
    }
}

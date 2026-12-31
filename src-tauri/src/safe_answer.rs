use tauri_plugin_dialog::{MessageDialogButtons, MessageDialogResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SafeAnswerFirst {
    pub(crate) safe: &'static str,
    pub(crate) risky: &'static str,
}

impl SafeAnswerFirst {
    pub(crate) fn buttons(self) -> MessageDialogButtons {
        MessageDialogButtons::OkCancelCustom(self.safe.to_string(), self.risky.to_string())
    }

    #[cfg(test)]
    pub(crate) fn first_button(self) -> Option<String> {
        match self.buttons() {
            MessageDialogButtons::OkCancelCustom(first, _) => Some(first),
            _ => None,
        }
    }

    pub(crate) fn risky_chosen(self, answer: &MessageDialogResult) -> bool {
        matches!(answer, MessageDialogResult::Custom(chosen) if chosen == self.risky)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASKED: SafeAnswerFirst = SafeAnswerFirst { safe: "Keep", risky: "Throw Away" };

    #[test]
    fn the_safe_answer_is_the_first_button_which_macos_gives_the_return_key() {
        assert!(matches!(ASKED.buttons(), MessageDialogButtons::OkCancelCustom(first, second) if first == "Keep" && second == "Throw Away"));
    }

    #[test]
    fn only_the_risky_button_itself_counts_as_the_risky_answer() {
        assert!(ASKED.risky_chosen(&MessageDialogResult::Custom("Throw Away".to_string())));
        for other in [MessageDialogResult::Custom("Keep".to_string()), MessageDialogResult::Ok, MessageDialogResult::Cancel, MessageDialogResult::Yes, MessageDialogResult::No] {
            assert!(!ASKED.risky_chosen(&other), "{other:?}");
        }
    }
}

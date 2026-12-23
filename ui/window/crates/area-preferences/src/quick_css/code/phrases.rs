// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/EditorPhrases.ts

//! The words in the code field itself.

macro_rules! phrases {
    ($($name:ident $text:literal,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Phrase { $($name,)* }

        pub fn phrase(phrase: Phrase) -> view::Str {
            match phrase { $(Phrase::$name => base::tr!($text),)* }
        }
    };
}

phrases! {
    Find "Find",
    Replace "Replace",
    Next "Next",
    Previous "Previous",
    All "All",
    MatchCase "Match case",
    Regexp "Regular expression",
    ByWord "Whole word",
    ReplaceAll "Replace all",
    Close "Close",
    CurrentMatch "Current match",
    OnLine "on line",
    GoToLine "Go to line",
    Go "Go",
    FoldedCode "Folded code",
    FoldedLines "Folded lines",
    UnfoldedLines "Unfolded lines",
    To "to",
    ControlCharacter "Control character",
    Diagnostics "Problems",
    NoDiagnostics "No problems.",
    Completions "Completions",
    SelectionDeleted "Selection deleted",
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/common/CodeElements.tsx

use super::{katex, Drawing};
use crate::highlight::{is_supported_highlight_language, use_highlighted_html};
use ui::components::copy_button::CopyButton;
use crate::text::convert_ansi_to_html;
use base::tr;
use css::{CodeElements, Markup as styles};
use markdown_ast::js;
use std::rc::Rc;
use view::prelude::*;

pub(super) fn block(language: Option<&str>, content: &str, with: &Rc<Drawing>) -> Node {
    if with.is_inline() {
        let line = js::one_line(content);
        return jsx! {
            <code
                className={styles::inline}
                data-flx="messaging.markdown.renderers.common.code-elements.code-block-renderer.code"
            >
                {js::trim(&line).to_owned()}
            </code>
        };
    }
    jsx! { <CodeBlock language={language.map(|language| Str::from(language.to_owned()))} content={content.to_owned()} /> }
}

fn normalise_language(language: &str) -> Option<String> {
    let first = js::trim(language).split(js::is_space).next().unwrap_or_default();
    (!first.is_empty()).then(|| first.to_lowercase())
}

fn container(flx: &'static str, copy: Node, content: Node) -> Node {
    jsx! {
        <div className={styles::codeContainer} data-flx={flx} data-markdown-block="code">{copy}{content}</div>
    }
}

#[component]
fn CodeBlock(language: Option<Str>, content: Str) -> Node {
    let normalised = language.as_deref().and_then(normalise_language);
    let is_katex = matches!(normalised.as_deref(), Some("katex" | "latex" | "tex"));
    let is_ansi = normalised.as_deref() == Some("ansi");
    let draws_katex = is_katex && katex::is_small_enough(&content);
    use_effect(draws_katex, move || {
        if draws_katex {
            katex::load();
        }
    });
    let highlighted = normalised.clone().filter(|_| !is_katex && !is_ansi).map(Str::from);
    let source = if highlighted.is_some() { content.clone() } else { Str::EMPTY };
    let html = use_highlighted_html(highlighted, source);
    let copy = jsx! {
        <CopyButton
            value={content.clone()}
            label={tr!("Copy code")}
            className={styles::codeActions}
            visibleClassName={styles::codeActionsVisible}
            iconClassName={CodeElements::icon}
        />
    };
    if is_katex {
        let drawn = if draws_katex && katex::is_loaded() { katex::draw(&content) } else { katex::Drawn::Wrong };
        return match drawn {
            katex::Drawn::Html(html) => jsx! {
                <div
                    className={styles::latexCodeBlock}
                    data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.div--3"
                    data-markdown-block="latex-code"
                >
                    <div
                        className={styles::codeContainer}
                        data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.div--4"
                    >
                        {copy}
                        <div
                            className={styles::latexContent}
                            dangerouslySetInnerHTML={html}
                            data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.div--5"
                        />
                    </div>
                </div>
            },
            katex::Drawn::Wrong => container(
                "messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.div--2",
                copy,
                jsx! {
                    <pre data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.pre">
                        <code
                            className={styles::hljs}
                            data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.code"
                        >
                            {content}
                        </code>
                    </pre>
                },
            ),
            katex::Drawn::Failed(why) => {
                let why: Str = if why.is_empty() { tr!("Unknown error") } else { why.into() };
                container(
                    "messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.div--6",
                    copy,
                    jsx! {
                        <pre data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.pre--2">
                            <code
                                className={styles::hljs}
                                data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.code--2"
                            >
                                {tr!("Error rendering LaTeX: {why}", why = &*why)}
                            </code>
                        </pre>
                    },
                )
            }
        };
    }
    if is_ansi {
        return container(
            "messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.div--7",
            copy,
            jsx! {
                <pre data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.pre--3">
                    <code
                        className={cx![styles::hljs, styles::ansiCode]}
                        dangerouslySetInnerHTML={convert_ansi_to_html(&content)}
                        data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.code--3"
                    />
                </pre>
            },
        );
    }
    let code = if normalised.is_some_and(|language| is_supported_highlight_language(&language)) {
        jsx! {
            <code
                key="highlighted"
                className={cx![styles::hljs, language]}
                dangerouslySetInnerHTML={html}
                data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.code--4"
            />
        }
    } else {
        jsx! {
            <code
                key="plain"
                className={styles::hljs}
                data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.code--5"
            >
                {content}
            </code>
        }
    };
    container(
        "messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.div--8",
        copy,
        jsx! { <pre data-flx="messaging.markdown.renderers.common.code-elements.rich-code-block-renderer.pre--4">{code}</pre> },
    )
}

# Libraries that stay as they are

Two things the window asks for only when a message needs them. They are not
part of the program's own file; `scripts/page.py` puts them under `/assets`.

| Folder | What | Version | Licence |
| --- | --- | --- | --- |
| `highlight/` | colours in code: `arborium.js`, `arborium_host.js` of `@arborium/arborium`, `grammar.js` of `@arborium/rust` (three lines changed, said in the file) | 2.18.2 | MIT or Apache-2.0 |
| `katex/` | formulas: `katex.min.js` | 0.19.1 | MIT |

The languages (tree-sitter as WebAssembly, 1 to 28 MB each) are taken from the
present window's own files: `grammars.txt` says which file is which language.
`worker.js` is ours and only joins the library's parts.

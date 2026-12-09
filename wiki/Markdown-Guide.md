# Markdown & WYSIWYG Guide

Wizzymark provides a **Typora-style seamless WYSIWYG** editing experience backed by standard Markdown files.

## Typora-Style Auto-Shortcuts

Typing any of the following prefixes at the start of a paragraph converts the block immediately:

| Prefix | Result |
| --- | --- |
| `# ` through `###### ` | Heading 1 through Heading 6 |
| `- `, `* `, or `+ ` | Bullet list item |
| `1. ` | Ordered list item |
| `- [ ] ` / `- [x] ` | Interactive task list checkbox |
| `> ` | Blockquote |
| ```` ```lang ```` | Fenced code block with optional language tag |
| `---`, `***`, or `___` | Horizontal rule |

## Inline Formatting

- **Bold**: `**bold**`
- *Italic*: `*italic*`
- ***Bold Italic***: `***both***`
- `Inline code`: `` `code` ``
- ~~Strikethrough~~: `~~strike~~`
- Links: `[label](https://example.com)`

Unfocused blocks render pure formatted output with zero raw syntax. Clicking any block edits it in place with live inline styling. Press `Ctrl+/` at any time to switch to full raw Markdown **Source Mode**.

## Tables

GitHub-flavored pipe tables render as clean striped grids in WYSIWYG mode and remain editable as standard Markdown in Source Mode:

```markdown
| Column A | Column B |
| --- | --- |
| Value 1 | Value 2 |
```

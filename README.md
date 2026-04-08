# Zed SwiftLint

A [SwiftLint](https://github.com/realm/SwiftLint) extension for [Zed](https://zed.dev).

It shows SwiftLint warnings and errors inline in Swift files.
Diagnostics refresh on open, edit (debounced), and save.

`swiftlint` installed and available in `PATH`.

Install this extension (or install as dev extension), then enable it for Swift:

```json
{
  "languages": {
    "Swift": {
      "language_servers": ["sourcekit-lsp", "swiftlint"]
    }
  }
}
```

## Optional Settings

Configure strict mode and extra SwiftLint parameters:

```json
{
  "lsp": {
    "swiftlint": {
      "settings": {
        "strict": true,
        "additionalParameters": ["--config", ".swiftlint-ci.yml"]
      }
    }
  }
}
```

## Development

To develop this extension, see [Developing Extensions](https://zed.dev/docs/extensions/developing-extensions).

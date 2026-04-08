# zed-swiftlint

SwiftLint diagnostics for Zed using `diagnostic-languageserver`.

## What this extension does

- Shows SwiftLint warnings/errors inline in Swift files.
- Installs `diagnostic-languageserver` automatically via npm.
- Uses `swiftlint lint --quiet --reporter json` for diagnostics.

## Requirements

- `swiftlint` must be installed and available in `PATH`.

## Usage

Install as a dev extension in Zed, then enable it for Swift:

```json
{
  "languages": {
    "Swift": {
      "language_servers": ["sourcekit-lsp", "swiftlint"]
    }
  }
}
```

## Optional: custom SwiftLint command/options

Override initialization options in `.zed/settings.json`:

```json
{
  "lsp": {
    "swiftlint": {
      "initialization_options": {
        "linters": {
          "swiftlint": {
            "command": "swiftlint",
            "args": ["lint", "--quiet", "--strict", "--reporter", "json", "%filepath"],
            "parseJson": {
              "sourceName": "file",
              "sourceNameFilter": true,
              "line": "line",
              "column": "character",
              "security": "severity",
              "message": "${reason} (${rule_id})"
            },
            "securities": {
              "Error": "error",
              "Warning": "warning"
            }
          }
        },
        "filetypes": {
          "swift": "swiftlint"
        }
      }
    }
  }
}
```

## Optional: `strict` and `additionalParameters`

If you don't provide custom `initialization_options`, this extension can build
the default SwiftLint command from `lsp.swiftlint.settings`:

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

This maps to:

```bash
swiftlint lint --quiet --strict --config .swiftlint-ci.yml --reporter json %filepath
```

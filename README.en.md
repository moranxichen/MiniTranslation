# MiniTranslation

[简体中文](README.md) · **English** · [日本語](README.ja.md)

A portable Windows translator that lives in the system tray. Double-tap <kbd>Ctrl</kbd> to start typing, press <kbd>Enter</kbd> to translate, then <kbd>Ctrl</kbd> + <kbd>Enter</kbd> to copy.

| x64 executable | x86 executable | Idle memory in the tray · x64 |
| --- | --- | --- |
| **466 KiB** | **411.5 KiB** | **≈ 1.5 MiB** private working set, **≈ 18.5 MiB** total working set |

A single EXE is all you need. The optional Chinese–English dictionaries download separately. MiniTranslation reads entries on demand without loading the entire dictionary into memory.

<details>
<summary>How were size and memory measured?</summary>

File sizes come from the [v0.4.0 release assets](https://github.com/moranxichen/MiniTranslation/releases/tag/v0.4.0) and exclude the dictionaries. Memory was measured on one Windows 11 x64 PC. A local x64 build of v0.4.0 had been running in the tray for about five hours with both dictionaries installed.

With the window hidden and no translations in progress, we sampled Windows process counters every five seconds for one minute. The figures are medians of 13 readings. The private working set (`WorkingSetPrivate`) counts physical memory exclusive to the process. The [total working set](https://learn.microsoft.com/en-us/windows/win32/memory/working-set) (`WorkingSet`) includes both private and shareable pages. Actual usage varies by system and workload.

</details>

**[Download for Windows x64](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-x64.exe)** · [Windows x86](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-x86.exe) · [Offline dictionaries](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-dictionaries.zip) · [All releases](https://github.com/moranxichen/MiniTranslation/releases)

![Double-tap Ctrl, look up rainbow offline, and click the second definition to copy it](assets/demos/quick-translate.gif)

**Chinese–English lookups start offline.** A local match needs no connection or API key. If the dictionary is missing, the entry isn't found, or you choose another language pair, MiniTranslation sends the original text to your selected service. MyMemory is the default and requires no key.

## Getting started

1. Download `MiniTranslation-x64.exe` for 64-bit Windows or `MiniTranslation-x86.exe` for 32-bit Windows. Keep the file in a permanent folder and double-click it. For [offline lookups](#offline-dictionaries), extract the dictionary ZIP into the same folder.
2. Double-tap Ctrl or click the tray icon. The input box takes focus and selects the previous text so you can type over it. Try `apple` and press Enter. Shift + Enter inserts a new line.
3. Definitions and alternative translations appear together. Scroll to see longer results. Click any entry to copy it. The Copy button and Ctrl + Enter copy the first entry by default, then the last one you clicked.
4. Press Esc or click outside the window to hide it. Open Settings with the gear icon or `Ctrl + ,`.

## Interface language and settings

On first launch, click the gear and choose **常规 → 界面语言 → English**, then **Save**. In English, the same control is under **Settings → General → Language**. Choose 简体中文 (default), English, or 日本語. The preview is immediate. Save keeps the change and Cancel restores the previous language. The interface language is independent of the translation target.

- **General** controls shortcuts, startup, selection translation, and the Mint, Ocean, Lilac, and Night themes.
- **Translation** lets you choose a service and target language, manage keys, or connect a [custom API](#custom-api).
- **Keywords** manages shortcuts for languages, services, and web searches. **Dictionary** shows installed dictionaries.

![Preview the four color themes, save Night, and look up starlight](assets/demos/themes.gif)

**Start at sign-in** is off by default. Enable it in Settings or the tray menu to start silently when you sign in to Windows. If you move the EXE, enable it again from the new location. To quit, press Ctrl + Q in the translator or right-click the tray icon and choose **Quit**.

## Offline dictionaries

Typed and selected text use the same dictionaries. Lookups match whole entries, including English words and phrases, and both simplified and traditional Chinese. English matching is case-insensitive. Sentences are never pieced together word by word. Results show **Offline** or the name of the online service. Web keywords still open your browser.

To install or update the dictionaries, extract `MiniTranslation-dictionaries.zip` beside the EXE.

```text
MiniTranslation-x64.exe
dictionaries/
  en-zh.mtd
  zh-en.mtd
  SOURCES.txt
  ECDICT-License.txt
  CC-BY-SA-4.0.txt
```

Under **Settings → Dictionary** you can see the entry count for each direction, open the folder, or refresh the counts. Replacing a file takes effect on the next lookup. If you install only one direction, the other uses your online service.

To build the indexes yourself, run the following command from the repository with Python 3.9 or later. The app itself does not require Python.

```powershell
python tools/download_dictionary.py
```

The default destination is `dist\dictionaries`. Use `--output` to specify another folder. English to Chinese uses [ECDICT](https://github.com/skywind3000/ECDICT). Chinese to English uses [CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cc-cedict). Keep the attribution and license files when redistributing dictionaries. CC-CEDICT and its converted data are licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).

## Customize the launch shortcut

Under **Settings → General**, click the shortcut next to **Open window**, press your preferred key or combination, and choose **Save**. Press Esc to cancel recording.

- **Double tap.** Press A once while recording. Later, tap A twice quickly to open the translator. T, Ctrl, and other single keys work the same way. The active app still receives both keystrokes, so avoid letters you type often. Repeated letters inside the translator won't trigger it.
- **Key combination.** If Listary already uses double Ctrl, try Ctrl + Alt + T. If the shortcut is taken, choose another combination.

## Translate selected text

**Off by default.** Turn on **Settings → General → Selection** and save. Select text in another app and press Ctrl + Alt + D. You can change this shortcut.

![Select sunflower in a document and press Ctrl + Alt + D to see its Chinese meaning](assets/demos/selection.gif)

MiniTranslation reads the selection through Windows UI Automation only when you press the shortcut. It leaves the clipboard untouched and treats the entire selection as literal text. Selecting `yd hello` translates those words without opening a web page.

Password fields are excluded. If an app doesn't expose its selection, copy and paste the text into the translator.

## Keywords

Inspired by [Listary web search](https://help.listary.com/zh-Hans/web-search), keywords are case-sensitive and require a trailing space. Combine a service with a language or language pair to override your defaults for one query. Local dictionaries still take priority over the specified translation service.

![Use jp followed by a space to translate 早上好 into Japanese, then press Ctrl + Enter to copy](assets/demos/keywords.gif)

| Input | What Enter does |
| --- | --- |
| `你好` | Translates Chinese into English in Auto mode |
| `jp 早上好` | Translates into Japanese. `jp` is an alias for `ja` |
| `fr>zh bonjour` | Translates explicitly from French to Chinese |
| `dl en 明天见` | Translates into English, using DeepL if the dictionary has no match |
| `youdao hello` | Looks up the word locally, then tries Youdao |
| `custom en>ja Good morning` | Uses your custom API to translate English into Japanese |
| `yd hello` | Opens Youdao in your browser. Other web shortcuts include `g` for Google Translate, `b` for Baidu Translate, and `wiki` for Chinese Wikipedia |
| `\it works` | Treats `it works` literally so `it` doesn't select Italian |

**Auto** translates Chinese into English and other languages into Chinese. The app recognizes Han characters, kana, Hangul, and Cyrillic, and otherwise assumes English. For Japanese written only in kanji or languages such as French, specify a language pair to avoid misidentification.

Supported codes are `zh` Chinese, `en` English, `ja` Japanese, `ko` Korean, `fr` French, `de` German, `es` Spanish, `ru` Russian, `it` Italian, and `pt` Portuguese.

Under **Settings → Keywords**, enter one rule per line. The right side can be a language code, language pair, service, or HTTPS URL. Include `{q}` in a URL for the encoded search text. An existing user-defined `custom` keyword takes precedence. Rename it to use the built-in `custom` command.

```text
英 = en
日中 = ja>zh
ms = microsoft
bing = https://www.bing.com/search?q={q}
```

## Translation services

Choose **Service** and **Target** under **Settings → Translation**. Enter any required credentials and save. To remove a stored key, clear the field and save. Check each provider's documentation for language support, quotas, and pricing.

When MyMemory returns multiple translations for the same input, MiniTranslation displays the alternatives without sending another request.

| Service and documentation | Keyword | API key field |
| --- | --- | --- |
| [MyMemory](https://mymemory.translated.net/doc/spec.php) | `mymemory` | No key. Up to 500 UTF-8 bytes per request, subject to [daily limits](https://mymemory.translated.net/doc/usagelimits.php) |
| [Youdao](https://ai.youdao.com/DOCSIRMA/html/trans/api/wbfy/index.html) | `youdao` | App ID and secret for text translation |
| [DeepL](https://developers.deepl.com/docs/getting-started/auth) | `deepl` or `dl` | Full API key including the `:fx` suffix for Free keys |
| [Google Cloud Translation](https://docs.cloud.google.com/translate/docs/authentication) | `google` | Project API key with Basic v2 enabled |
| [Microsoft Azure Translator](https://learn.microsoft.com/en-us/azure/ai-services/translator/text-translation/reference/authentication) | `microsoft` | Key for a global single-service resource. Include the region for regional or multi-service resources |
| [Custom API](#custom-api) | `custom` | Optional Bearer key or `{key}` in the JSON body |

Separate two credentials with a vertical bar and no spaces. Use `appID|secret` for Youdao and `key|region` for regional Microsoft resources, for example `key|eastasia`.

### Custom API

In **Settings → Translation**, set **Service** to **Custom API**. The app sends a JSON POST request and expects a JSON response. Configure these fields, then save.

1. **Endpoint** — Enter a full HTTPS URL such as `https://example.com/translate`. Omit credentials, query parameters, and fragments. HTTP is allowed only for `localhost` and `127.0.0.1`. A port is optional.
2. **API key** — Leave blank if authentication isn't required. The default is an `Authorization: Bearer` header. If the service expects a key in the body, use `"api_key":"{key}"` in the template instead. **Enter the actual key only in the API key field.**
3. **JSON body** — Leave blank for the default template below. Custom templates must include `{text}` in a string value. `{source}` and `{target}` stand for language codes. Quotes and line breaks in the input are escaped automatically.
4. **Result path** — Leave blank to detect common fields such as `translation`, `translatedText`, and `translations`. Otherwise specify a dotted path with zero-based array indexes, such as `data.0.text`. A string array yields multiple candidates.

Default template

```json
{"text":"{text}","source":"{source}","target":"{target}"}
```

Request for `custom en>ja Good morning`

```json
{"text":"Good morning","source":"en","target":"ja"}
```

For this response, leave the path blank or enter `translation`.

```json
{"translation":"おはようございます"}
```

## Privacy and permissions

- Keywords are parsed locally while you type. A local match stays on your device. Other translations go to the selected service. MyMemory sends text as an HTTPS query parameter. Web searches may appear in browser history. Avoid submitting sensitive data.
- Double taps use Windows Raw Input. The app tracks only the trigger key's state and timing and keeps no translation history.
- Settings, including keywords, endpoints, request templates, and result paths, are stored in plain text in `%LOCALAPPDATA%\MiniTranslation\settings.json`. Keys entered in **API key** go to Windows Credential Manager, grouped by service or by the full custom endpoint.
- A custom API receives the input and any configured key. Use only trusted services.
- No administrator rights are required. Startup uses the current user's Run registry key. Before uninstalling, disable startup, quit, and delete the EXE. Remove the settings, dictionaries, and saved credentials separately if desired.

## Building and testing

### GitHub Actions

The [Windows workflow](.github/workflows/release.yml) builds x86 and x64 with Rust and MSVC, links the C runtime statically, and checks the architecture of each EXE.

- Push to `main` or run [Actions](https://github.com/moranxichen/MiniTranslation/actions/workflows/release.yml) manually with `release_tag` blank to download both builds.
- Push a tag beginning with `v` to publish both executables after both builds succeed. The dictionary ZIP includes its licenses. If dictionary sources are unavailable, the executables can still ship.
- To recover a release, run the workflow from `main` with an existing `release_tag` such as `v0.4.0`. It builds the tagged source and adds only missing assets.

### Local build

The app uses Rust, Win32, and Windows WinHTTP. Install stable Rust for MSVC, Visual Studio C++ Build Tools, and the Windows SDK. Run these commands from the repository root.

```powershell
cargo test --locked
cargo build --locked --release
New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item -LiteralPath .\target\release\MiniTranslation.exe -Destination .\dist\MiniTranslation.exe
.\dist\MiniTranslation.exe
```

Default tests make no translation requests. The optional `cargo test --locked live_mymemory -- --ignored` sends `Hello world` to MyMemory and checks for a Chinese response.

Build and package the optional dictionaries separately.

```powershell
python tools/download_dictionary.py
Compress-Archive -LiteralPath .\dist\dictionaries -DestinationPath .\dist\MiniTranslation-dictionaries.zip -Force
```

The source code is available under the [MIT License](LICENSE). See [Offline dictionaries](#offline-dictionaries) for data licenses.

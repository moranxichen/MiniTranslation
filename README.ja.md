# MiniTranslation

[简体中文](README.md) · [English](README.en.md) · **日本語**

インストール不要の軽量な Windows 常駐型翻訳ツールです。<kbd>Ctrl</kbd> を 2 回押して入力し、<kbd>Enter</kbd> で翻訳、<kbd>Ctrl</kbd> + <kbd>Enter</kbd> で訳文をコピーできます。

| x64 版の EXE | x86 版の EXE | タスクトレイでの待機時メモリ使用量 · x64 |
| --- | --- | --- |
| **466 KiB** | **411.5 KiB** | プライベートワーキングセット **約 1.5 MiB**、ワーキングセット全体 **約 18.5 MiB** |

EXE ファイル 1 つで起動できます。別途ダウンロードできる英中・中英辞書は、検索時に必要な部分だけを読み込みます。

<details>
<summary>ファイルサイズとメモリ使用量の測定条件</summary>

ファイルサイズは [v0.4.0 の配布ファイル](https://github.com/moranxichen/MiniTranslation/releases/tag/v0.4.0) の値で、別配布の辞書は含みません。メモリ使用量は Windows 11 x64 の PC 1 台で測定しました。ローカルでビルドした v0.4.0 x64 版に両方向の辞書を導入し、タスクトレイに約 5 時間常駐させた状態です。

翻訳ウィンドウを閉じて翻訳処理がない状態で、Windows のプロセスのパフォーマンスカウンターを 60 秒間、5 秒ごとに読み取り、全 13 回の中央値を求めました。プライベートワーキングセット（`WorkingSetPrivate`）はプロセスが専有する物理メモリです。[ワーキングセット全体](https://learn.microsoft.com/ja-jp/windows/win32/memory/working-set)（`WorkingSet`）には、専有分と共有可能なページの両方が含まれます。実際の使用量は環境や操作によって変わります。

</details>

**[Windows x64 版をダウンロード](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-x64.exe)** · [Windows x86 版](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-x86.exe) · [英中・中英オフライン辞書](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-dictionaries.zip) · [すべてのリリース](https://github.com/moranxichen/MiniTranslation/releases)

![Ctrl を 2 回押して rainbow を辞書で検索し、2 番目の語義をクリックしてコピー](assets/demos/quick-translate.gif)

**英語と中国語の間では、まずローカル辞書を検索します。** 該当する項目があれば、ネット接続も API キーも不要です。辞書が未導入の場合、見つからない場合、日本語などほかの言語を使う場合は、選択した翻訳サービスに原文を送信します。初期設定の MyMemory はキーなしで使えます。

## 使い始める

1. 64 ビット版 Windows では `MiniTranslation-x64.exe`、32 ビット版では `MiniTranslation-x86.exe` をダウンロードします。保存場所を決めて EXE をダブルクリックします。[オフライン辞書](#オフライン辞書)を使う場合は同じフォルダーに辞書 ZIP を展開してください。
2. Ctrl を 2 回押すか、トレイアイコンをクリックします。入力欄にフォーカスが移り、前回の文字列が選択されるので、そのまま上書きできます。試しに `apple` と入力して Enter を押してください。Shift + Enter で改行できます。
3. 語義や訳文の候補が一覧で表示されます。長い場合はスクロールできます。候補をクリックすると、その項目だけをコピーします。コピーボタンと Ctrl + Enter は、最初は先頭の候補を、クリック後は最後に選んだ候補をコピーします。
4. Esc を押すか、ウィンドウの外をクリックすると非表示になります。歯車アイコンまたは `Ctrl + ,` で設定を開きます。

## 表示言語と設定

初回は歯車アイコンをクリックし、**「常规」→「界面语言」→「日本語」** を選び、「保存」をクリックします。日本語表示では「設定 → 一般 → 表示言語」から簡体中文（初期設定）、English、日本語を選べます。選択するとすぐに表示が切り替わり、「保存」で確定、「キャンセル」で元に戻ります。表示言語を変更しても翻訳先は変わりません。

- **一般** では、起動キー、ログイン時の起動、選択翻訳を設定し、ミント、オーシャン、ライラック、ダークの 4 テーマをプレビューできます。
- **翻訳** では、翻訳サービスと翻訳先の選択、API キーの管理、[カスタム API](#カスタム-api) の設定ができます。
- **キーワード** では言語、翻訳サービス、ウェブ検索のショートカットを編集できます。**辞書** では導入済みの辞書を確認できます。

![4 種類のテーマをプレビューし、ダークを保存して starlight を検索](assets/demos/themes.gif)

「ログイン時に起動」は初期設定でオフです。設定画面またはトレイアイコンの右クリックメニューからオンにすると、Windows へのログイン時に画面を表示せずに起動します。EXE を移動したら、新しい場所で再度オンにしてください。完全に終了するには、翻訳画面で Ctrl + Q を押すか、トレイメニューから「終了」を選びます。

## オフライン辞書

直接入力と選択翻訳では同じ辞書を使います。英単語、登録済みのフレーズ、簡体字・繁体字の中国語を見出し語単位で照合します。英字の大文字と小文字は区別しません。文を単語に分解して訳をつなぎ合わせる処理は行いません。結果欄には「オフライン辞書」または利用した翻訳サービス名が表示されます。ウェブ検索キーワードはブラウザーで開きます。

辞書を導入・更新するには、`MiniTranslation-dictionaries.zip` を EXE と同じフォルダーに展開します。

```text
MiniTranslation-x64.exe
dictionaries/
  en-zh.mtd
  zh-en.mtd
  SOURCES.txt
  ECDICT-License.txt
  CC-BY-SA-4.0.txt
```

「設定 → 辞書」では、方向別の登録件数の確認、辞書フォルダーの表示、状態の更新ができます。ファイルを差し替えると、次の検索から反映されます。片方向だけ導入した場合、逆方向の翻訳にはオンラインサービスを使います。

自分で辞書を作成する場合は、Python 3.9 以降を使ってリポジトリのルートで次のコマンドを実行します。アプリの実行に Python は不要です。

```powershell
python tools/download_dictionary.py
```

既定の出力先は `dist\dictionaries` です。`--output` で変更できます。英中辞書には [ECDICT](https://github.com/skywind3000/ECDICT)、中英辞書には [CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cc-cedict) を使用しています。再配布時には出典とライセンスのファイルを同梱してください。CC-CEDICT とその変換データには [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) が適用されます。

## 起動キーの変更

「設定 → 一般」の「起動キー」の横にあるボタンをクリックし、使いたいキーを押して「保存」します。キーの登録中は Esc でキャンセルできます。

- **同じキーを 2 回押す** — 登録時に A を 1 回押すと、以後は A を素早く 2 回押して起動できます。T や Ctrl も同様です。元のアプリにもキー入力が届くため、よく使う文字は避けてください。翻訳画面内で同じ文字を続けて入力しても起動操作にはなりません。
- **キーの組み合わせ** — Listary で Ctrl の 2 回押しを使っている場合は、Ctrl + Alt + T などを登録できます。競合する場合は別の組み合わせを選んでください。

## 選択翻訳

**初期設定ではオフです。** 「設定 → 一般 → 選択翻訳」をオンにして保存します。ほかのアプリで文字列を選択し、Ctrl + Alt + D を押すと翻訳できます。選択キーは変更できます。

![文章中の sunflower を選択し、Ctrl + Alt + D で中国語の訳を表示](assets/demos/selection.gif)

選択キーを押したときだけ Windows UI Automation で選択範囲を取得します。クリップボードの読み書きは行いません。キーワードも解釈しないので、`yd hello` を選択した場合はブラウザーを開かず、文字列全体を翻訳します。

パスワード欄は対象外です。選択範囲を取得できないアプリでは、原文をコピーして翻訳画面に貼り付けてください。

## キーワード

[Listary のウェブ検索](https://help.listary.com/zh-Hans/web-search)を参考にした機能です。キーワードは大文字と小文字を区別します。後ろにスペースを入れてください。サービス名と翻訳先または言語ペアを組み合わせて、今回だけ設定を変更できます。サービスを指定しても、英中・中英ではローカル辞書を優先します。

![jp とスペースを入力して「早上好」を日本語に翻訳し、Ctrl + Enter でコピー](assets/demos/keywords.gif)

| 入力 | Enter を押したときの動作 |
| --- | --- |
| `你好` | 自動切替で中国語から英語に翻訳 |
| `jp 早上好` | 日本語に翻訳。`jp` は `ja` の別名 |
| `fr>zh bonjour` | フランス語から中国語への翻訳を指定 |
| `dl en 明天见` | 英語に翻訳。辞書にない場合は DeepL を使用 |
| `youdao hello` | 辞書にない場合は有道翻訳を使用 |
| `custom en>ja Good morning` | 設定済みのカスタム API で英語から日本語に翻訳 |
| `yd hello` | ブラウザーで有道辞書を開く。`g` は Google 翻訳、`b` は百度翻訳、`wiki` は中国語版ウィキペディア |
| `\it works` | 先頭の `it` をイタリア語の指定と解釈せず、`it works` をそのまま翻訳 |

**自動切替** では中国語を英語に、それ以外を中国語に翻訳します。漢字、仮名、ハングル、キリル文字から言語を推定し、それ以外は英語とみなします。漢字だけの日本語やフランス語などは誤判定しやすいため、言語ペアを明示してください。

対応言語は `zh` 中国語、`en` 英語、`ja` 日本語、`ko` 韓国語、`fr` フランス語、`de` ドイツ語、`es` スペイン語、`ru` ロシア語、`it` イタリア語、`pt` ポルトガル語です。

「設定 → キーワード」で 1 行に 1 件ずつルールを記入します。右辺には言語コード、言語ペア、サービス名、または HTTPS URL を指定できます。URL 内の `{q}` にはエンコードされた検索語が入ります。以前から `custom` というキーワードを定義していた場合は、そのルールが優先されます。内蔵コマンドを使うには既存のルールを改名してください。

```text
英 = en
日中 = ja>zh
ms = microsoft
bing = https://www.bing.com/search?q={q}
```

## 翻訳サービス

「設定 → 翻訳」で「翻訳サービス」と「訳文」の言語を選び、必要に応じて API キーを入力して保存します。キーを削除するには欄を空にして保存します。対応言語、利用上限、料金は各サービスの公式資料をご確認ください。

MyMemory が同じ原文に対して複数の訳を返した場合は、原文を再送せずに候補をまとめて表示します。

| サービスと公式資料 | キーワード | API キー欄 |
| --- | --- | --- |
| [MyMemory](https://mymemory.translated.net/doc/spec.php) | `mymemory` | キー不要。1 回 500 UTF-8 バイトまで。[1 日の利用上限](https://mymemory.translated.net/doc/usagelimits.php)あり |
| [有道翻訳](https://ai.youdao.com/DOCSIRMA/html/trans/api/wbfy/index.html) | `youdao` | テキスト翻訳用のアプリ ID とシークレット |
| [DeepL](https://developers.deepl.com/docs/getting-started/auth) | `deepl` または `dl` | Free プランでは末尾の `:fx` を含むキー全体 |
| [Google Cloud Translation](https://docs.cloud.google.com/translate/docs/authentication) | `google` | Basic v2 を有効にしたプロジェクトの API キー |
| [Microsoft Azure Translator](https://learn.microsoft.com/ja-jp/azure/ai-services/translator/text-translation/reference/authentication) | `microsoft` | グローバルの単一サービスではキーのみ。リージョン指定または複数サービスの場合はリージョンも必要 |
| [カスタム API](#カスタム-api) | `custom` | Bearer キーまたは本文中の `{key}`。認証不要なら空欄 |

2 つの値は空白を入れずに半角の縦棒で区切ります。有道翻訳は `アプリID|シークレット`、Microsoft のリージョン指定は `キー|リージョン`（例 `key|eastasia`）の形式です。

### カスタム API

「設定 → 翻訳 → 翻訳サービス」で「カスタム API」を選びます。JSON を POST し、JSON で応答を受け取ります。次の 4 項目を設定して保存してください。

1. **API の URL** — `https://example.com/translate` のような完全な HTTPS URL を指定します。認証情報、クエリ、フラグメントは含めないでください。HTTP は `localhost` と `127.0.0.1` のみ使えます。ポートも指定できます。
2. **API キー** — 認証不要なら空欄にします。既定では `Authorization: Bearer` ヘッダーで送信します。本文で渡す場合はテンプレートに `"api_key":"{key}"` を指定します。**実際のキーは必ず API キー欄だけに入力してください。**
3. **送信 JSON** — 空欄の場合は下記の既定テンプレートを使います。自作する場合は文字列の値に原文を表す `{text}` を含めます。`{source}` と `{target}` は原文と訳文の言語コードです。原文中の引用符と改行は自動でエスケープされます。
4. **結果パス** — 空欄の場合は `translation`、`translatedText`、`translations` などを自動検出します。`data.0.text` のように項目名と 0 から始まる配列の添字をドットで区切って指定することもできます。文字列の配列は複数の候補として表示されます。

既定のリクエストテンプレート

```json
{"text":"{text}","source":"{source}","target":"{target}"}
```

`custom en>ja Good morning` と入力したときのリクエスト本文

```json
{"text":"Good morning","source":"en","target":"ja"}
```

次の応答では、結果パスは空欄または `translation` で取得できます。

```json
{"translation":"おはようございます"}
```

## プライバシーと権限

- キーワードは入力中に端末内で解析されます。辞書で見つかった原文は外部に送信しません。見つからない場合は選択した翻訳サービスに送信します。MyMemory では HTTPS のクエリに原文が含まれます。ウェブ検索はブラウザーの履歴に残る場合があるので、機密情報の入力は避けてください。
- キーの 2 回押しは Windows Raw Input を利用し、対象キーの状態とタイミングだけを追跡します。翻訳履歴は保存しません。
- キーワード、API の URL、リクエストテンプレート、結果パスなどは `%LOCALAPPDATA%\MiniTranslation\settings.json` に平文で保存されます。API キー欄に入力したキーは Windows 資格情報マネージャーに、内蔵サービスはサービス名ごと、カスタム API は完全な URL ごとに保存します。
- カスタム API には原文と設定したキーが送られます。信頼できるサービスだけを指定してください。
- 管理者権限は不要です。自動起動には現在のユーザーのレジストリの Run キーを使います。削除時は自動起動をオフにしてアプリを終了し、EXE を削除します。必要に応じて設定、辞書、資格情報も削除してください。

## ビルドとテスト

### GitHub Actions

[Windows 用ワークフロー](.github/workflows/release.yml) は Rust と MSVC で x86 版と x64 版をビルドし、C ランタイムを静的リンクして各 EXE のアーキテクチャを確認します。

- `main` にプッシュするか、[Actions](https://github.com/moranxichen/MiniTranslation/actions/workflows/release.yml) で `release_tag` を空欄にして手動実行すると、両方の EXE をダウンロードできます。
- `v` で始まるタグをプッシュすると、両方のビルドが成功した時点で GitHub Release が作成されます。辞書とライセンスは別の ZIP にまとめられます。辞書の取得に失敗しても EXE は公開されます。
- 公開をやり直す場合は `main` から手動実行し、`release_tag` に `v0.4.0` など既存のタグを指定します。タグのソースをビルドし、不足しているファイルだけを追加します。

### ローカルビルド

アプリは Rust、Win32、Windows 標準の WinHTTP を使用しています。安定版 Rust の MSVC ツールチェーン、Visual Studio C++ ビルドツール、Windows SDK をインストールし、リポジトリのルートで実行します。

```powershell
cargo test --locked
cargo build --locked --release
New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item -LiteralPath .\target\release\MiniTranslation.exe -Destination .\dist\MiniTranslation.exe
.\dist\MiniTranslation.exe
```

通常のテストでは翻訳 API に接続しません。任意の `cargo test --locked live_mymemory -- --ignored` は MyMemory に `Hello world` を送信し、中国語の訳文が返るかを確認します。

必要に応じて、辞書を別途作成してパッケージ化できます。

```powershell
python tools/download_dictionary.py
Compress-Archive -LiteralPath .\dist\dictionaries -DestinationPath .\dist\MiniTranslation-dictionaries.zip -Force
```

ソースコードは [MIT ライセンス](LICENSE) で公開しています。辞書のライセンスは[オフライン辞書](#オフライン辞書)をご覧ください。

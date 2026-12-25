# Telegram 查詢與推播範例 / Telegram query & push example

以 Python 標準函式庫（免安裝套件）串接本機 `taiwan-construction-network` REST API，提供 Telegram 指令查詢與訂閱推播（新增／變更去重）。

A standard-library-only Python example that connects this platform's local REST API to Telegram for command queries and subscription pushes (new/changed items, de-duplicated).

## 安全 / Security

- Bot token 只從環境變數 `TELEGRAM_BOT_TOKEN` 讀取，**不要寫入 repo、不要貼到公開聊天室**。
- 只有 `TELEGRAM_ALLOWED_CHAT_IDS` 白名單內的 chat 可查詢與訂閱；未授權者僅能用 `/id` 取得自己的 chat id。
- 訂閱狀態存於本機 `telegram/telegram_subscriptions.json`（已列入 `telegram/.gitignore`），不含 token。

The token is read only from `TELEGRAM_BOT_TOKEN`; never commit it. Only allow-listed chat IDs can query or subscribe; others can only use `/id`. Subscription state stays in a local git-ignored JSON file without the token.

## 啟動 / Run

先啟動平台（`http://127.0.0.1:8910`），向 BotFather 建立自己的 bot，然後：

```bash
export TELEGRAM_BOT_TOKEN='<your-bot-token>'
export TELEGRAM_ALLOWED_CHAT_IDS='<your chat id, comma-separated for multiple>'
python3 telegram/bot.py
```

不知道 chat id 時，先只設 token 啟動，對 bot 傳 `/id`，再把回覆值加入白名單並重新啟動。

可選環境變數：`CONSTRUCTION_API_BASE`（預設 `http://127.0.0.1:8910`）、`TELEGRAM_PUSH_INTERVAL_SECS`（推播檢查間隔，預設 1800 秒）、`TELEGRAM_STATE_PATH`。

Start the platform first, create your own bot with BotFather, then set the two environment variables above. If you do not know your chat ID, start with only the token, send `/id`, add the returned value to the allow-list, and restart.

## 指令 / Commands

| 指令 | 說明 |
|---|---|
| `/status` | 平台狀態與目前專案名稱/工項數 |
| `/examples` | 6 個範例的總工期、完工日、要徑長度 |
| `/example [id]` | 指定範例 CPM 結果與要徑 |
| `/project` | 目前專案（存檔或示範）概況 |
| `/critical` | 目前專案里程碑與未完成工項提示 |
| `/tasks [關鍵字]` | 目前專案工項查詢（工期/進度/前置） |
| `/subscribe [關鍵字]` | 訂閱目前專案工項新增/變更推播（指紋去重，以目前工項為基準） |
| `/unsubscribe`、`/subscriptions` | 取消／查看訂閱 |
| `/id` | 顯示 chat id |

也可直接輸入「狀態」、「範例」、「專案」、「要徑」。

## 測試 / Test

```bash
python3 telegram/bot.py --self-test          # 離線邏輯測試 / offline logic test
python3 -m unittest discover -s telegram -v  # 單元測試（含 mock 推播去重）/ unit tests incl. mock push dedup
python3 telegram/bot.py --dry-run            # 查詢本機 API 並印出，不連 Telegram / query local API, no Telegram
```

## 限制 / Limitations

- 範例採 long polling、單機 JSON 狀態，適合個人／小規模使用；多人正式服務請改 webhook、資料庫與權限控管。
- 推播監看目前專案（`/api/project` 存檔或示範）工項的指紋變更；專案未存檔時監看的是示範資料。CPM 重算請用平台 UI/API，本範例不寫入專案。
- Long polling with a single-machine JSON state; for multi-user production use a webhook, a database, and proper access control.
- Pushes watch fingerprint changes of tasks in the current project (`/api/project`, saved or demonstration). CPM recomputation and project edits belong in the UI/API; this example never writes the project.

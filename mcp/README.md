# MCP 調用說明 / MCP Invocation — taiwan-construction-network

台灣公共工程施工網圖管控平台 / Taiwan Public-Works Construction Network (CPM) Platform · Creator: HHHuang · MIT

## 現況（誠實標示）/ Current state

**本 repo 未內建 MCP server**，也未發布 MCP 套件。服務本體是本機 HTTP（Rust axum，`http://127.0.0.1:8910`）；AI Agent 目前應直接以 HTTP/curl 呼叫（見 [../SKILL.md](../SKILL.md) 與 [../docs/API.md](../docs/API.md)）。若你的 MCP host 需要 tool 介面，可用任一通用 HTTP-to-MCP wrapper 把下表端點逐一映射為 tool；映射是呼叫端設定，不是本 repo 提供的程式。

**This repo does not ship an MCP server.** Call the local HTTP API directly, or map the endpoints below to tools with a generic HTTP-to-MCP wrapper on the caller side.

## 建議 tool 映射 / Suggested tool mapping

| Tool 名稱（建議） | 對應 HTTP | 用途 |
|---|---|---|
| `taiwan_construction_network_get_api_health` | GET `/api/health` | 健康檢查 |
| `taiwan_construction_network_get_api_examples` | GET `/api/examples` | 範例庫清單（6範例） |
| `taiwan_construction_network_get_api_example_id` | GET `/api/example?id=` | 指定範例+CPM結果；id: wastewater|building|bridge|river|sewer|road，省略=wastewater |
| `taiwan_construction_network_get_api_project` | GET `/api/project` | 讀取存檔（無存檔回示範專案） |
| `taiwan_construction_network_put_api_project` | PUT `/api/project` | 覆寫存檔（寫入DATA_DIR/project.json） |
| `taiwan_construction_network_post_api_cpm` | POST `/api/cpm` | CPM計算（不存檔） |
| `taiwan_construction_network_post_api_import` | POST `/api/import` | 匯入排程 |
| `taiwan_construction_network_post_api_export` | POST `/api/export` | 匯出排程 |

## Wrapper 設定要點 / Wrapper configuration notes

- Base URL 固定 `http://127.0.0.1:8910`；先以 `GET /api/health` 健康檢查，服務未啟動時回報錯誤，不要回傳假造資料。
- Tool 的 input schema 直接採 [../docs/API.md](../docs/API.md) 表格的「輸入」欄；輸出原樣回傳 JSON/CSV/GeoJSON，錯誤時回傳 HTTP 狀態碼與錯誤訊息。
- 寫入型端點（POST/PUT）若有覆寫或持久化效果，wrapper 應標示為需確認操作，不要自動重試。
- 金鑰類參數（如有）只能由使用者當次提供或經環境變數注入 wrapper，**不得**寫入 wrapper 設定檔後 commit、不得寫入本 repo 任何檔案；文件與範例一律佔位符。
- 服務僅綁 127.0.0.1；wrapper 與服務應在同一台機器，不要為了遠端 MCP 把服務改綁公網位址。

## 設定範例 / Configuration example（通用 wrapper 概念示意，非本 repo 提供的程式）

```json
{
  "mcpServers": {
    "taiwan-construction-network": {
      "command": "<your-http-to-mcp-wrapper>",
      "args": ["--base-url", "http://127.0.0.1:8910"],
      "env": {}
    }
  }
}
```

實際欄位依你使用的 MCP host / wrapper 文件為準；重點是 base URL 指向本機服務且不內嵌任何金鑰。

## 直接呼叫範例 / Direct call examples

```bash
curl http://127.0.0.1:8910/api/health
curl http://127.0.0.1:8910/api/examples
curl "http://127.0.0.1:8910/api/example?id=building"
# 先取範例project再算CPM（延遲模擬：delays以工項code加天數）
curl -X POST http://127.0.0.1:8910/api/cpm -H 'content-type: application/json' \
  -d '{"project": {"name":"demo","start_date":"2026-01-01","data_date":"2026-01-01","tasks":[{"code":"A","name":"開工","duration":5},{"code":"B","name":"施工","duration":10,"preds":[{"code":"A","type":"FS","lag":0}]}]},"threshold":0,"delays":{"B":3}}'
curl -X POST http://127.0.0.1:8910/api/import -H 'content-type: application/json' \
  -d '{"format":"csv","content":"code,name,duration,preds\nA,開工,5,\nB,施工,10,A:FS"}'
```

## 限制 / Limitations

- 工期以日曆天計，未含工作日曆、假日與天候停工；正式排程應依契約工期計算方式另行換算。
- MS Project XML為子集：資源、行事曆、限制日期、基準、權重與落後事由不匯入匯出，無法對應欄位列warnings。
- S曲線實際線依實際開始日至資料日期與完成%推估，非逐日實績。
- 單機單專案存檔（data/project.json），無多使用者與權限控管，僅綁127.0.0.1。

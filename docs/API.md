# API 說明 / API Reference — taiwan-construction-network

台灣公共工程施工網圖管控平台 / Taiwan Public-Works Construction Network (CPM) Platform · Creator: HHHuang · MIT

Base URL: `http://127.0.0.1:8910`（僅綁 127.0.0.1、無登入、無需 Authorization header；個別端點的金鑰需求見下表與限制）

公共工程施工網圖（CPM/AON）排程管控：要徑、總浮時、甘特、基準（baseline）、S曲線、延遲模擬，CSV/JSON/MS Project XML子集匯入匯出，6個範例網路。CPM schedule control with critical path, float, baseline, S-curve, delay simulation and CSV/JSON/MS Project XML-subset import/export.

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8910
curl http://127.0.0.1:8910/api/health
```

環境變數 / Environment: `PORT`（預設8910）、`IDLE_TIMEOUT_SECS`（預設600，0停用）、`DATA_DIR`（預設`data`，存檔`project.json`）。

## 端點 / Endpoints

| 方法 Method | 路徑 Path | 說明 Description | 輸入 Input | 輸出 Output |
|---|---|---|---|---|
| GET | `/` | 網頁介面 Web UI | - | HTML |
| GET | `/api/health` | 健康檢查 | - | JSON {status,service,version} |
| GET | `/api/examples` | 範例庫清單（6範例） | - | JSON {examples[{id,name,name_en,is_synthetic,source_urls,task_count,relation_count,duration}]} |
| GET | `/api/example?id=` | 指定範例+CPM結果；id: wastewater|building|bridge|river|sewer|road，省略=wastewater | query id? | JSON {project,cpm} |
| GET | `/api/project` | 讀取存檔（無存檔回示範專案） | - | JSON {project,saved} |
| PUT | `/api/project` | 覆寫存檔（寫入DATA_DIR/project.json） | Project JSON（name,start_date,data_date,tasks[]必填欄位見下） | JSON {ok} |
| POST | `/api/cpm` | CPM計算（不存檔） | {project,threshold?=0,delays?{code:天數}} | JSON {duration,finish_date,critical_path[],tasks[{code,es,ef,ls,lf,tf,ff,critical,driving_pred,es_date,ef_date,ls_date,lf_date,planned_pct}]} |
| POST | `/api/import` | 匯入排程 | {format:"csv|json|xml",content:"..."} | JSON {project,warnings[],cpm}（CPM失敗時cpm_error） |
| POST | `/api/export` | 匯出排程 | {format:"csv|json|xml",project} | JSON {content,filename,warnings[]} |

## curl 範例 / Examples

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

## 輸入輸出 / Input & output

Project必填：name、start_date、data_date（YYYY-MM-DD）、tasks[]；Task必填code、name、duration（日曆天），其餘（wbs、milestone、weight、preds[{code,type:FS|SS|FF|SF,lag}]、actual_start/finish、percent、remaining等）皆有預設。請求body上限2MiB。CSV的preds欄格式為`code:FS`（多筆以`;`分隔、lag如`A:FS+2`）。錯誤回400 JSON {error}。PUT會覆寫單機存檔，呼叫前先GET /api/project備份並經使用者確認。

## 錯誤處理 / Errors

參數不合法時回 4xx 與 JSON 錯誤訊息（部分端點為中英雙語 `{error,error_zh}`）；上游資料抓取失敗時，具快取的端點回舊快取並標示 `stale`，無快取時回 502 類錯誤。Agent 應把錯誤原文與狀態碼回報使用者，不要以猜測值替代。On error, report the status code and message verbatim; do not substitute guessed values.

## 限制與安全 / Limitations & safety

- 工期以日曆天計，未含工作日曆、假日與天候停工；正式排程應依契約工期計算方式另行換算。
- MS Project XML為子集：資源、行事曆、限制日期、基準、權重與落後事由不匯入匯出，無法對應欄位列warnings。
- S曲線實際線依實際開始日至資料日期與完成%推估，非逐日實績。
- 單機單專案存檔（data/project.json），無多使用者與權限控管，僅綁127.0.0.1。

- 僅綁127.0.0.1、免金鑰、無外部請求。PUT /api/project為覆寫型寫入，Agent須先備份現有存檔並取得使用者確認，不得自動重試。
- 金鑰/token 不得寫入 repo 或文件；範例一律佔位符。Never write keys/tokens into the repo or docs.

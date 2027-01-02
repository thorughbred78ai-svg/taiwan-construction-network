# Taiwan Construction Network — CPM schedules engineers can audit

> **Pain point:** Schedule tools are expensive black boxes. This self-built CPM engine renders network and Gantt charts with baseline, S-curve and delay simulation.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-construction-network && cd taiwan-construction-network && cargo run --release → http://127.0.0.1:8910`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣公共工程施工網圖管控平台（taiwan-construction-network）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-construction-network)](https://github.com/thorughbred78ai-svg/taiwan-construction-network/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-construction-network.git && cd taiwan-construction-network && cargo run --release`，然後開啟 <http://127.0.0.1:8910>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-construction-network/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。**非官方工具，與任何機關無隸屬關係；計算結果應經監造與機關核定後據以辦理，不得作為展延、逾期或歸責認定之唯一依據。**

Rust axum 單一服務（綁 `127.0.0.1:8910`，前端內嵌 binary、無外部圖表庫/CDN、離線可用、免金鑰），自建要徑法（CPM）引擎與自繪 SVG 網圖/甘特圖：

- **CPM 引擎**：AON 節點；關係 FS/SS/FF/SF + lag（含負 lag、養護 FS+28）統一轉開始時間限制；Kahn 拓撲排序、cycle 回報具體路徑；前推 ES/EF、後推 LS/LF、總浮時 TF=LS−ES、自由浮時依各後續關係取最小；要徑 TF≤門檻（可調，預設 0）並標 driving predecessor；里程碑工期 0
- **工項編輯**：增刪改、工期/前置關係編輯（格式 `代碼:FS+28`，分號分隔），即時重算，要徑自動紅色標示
- **網圖視覺化**：SVG AON 節點（ES｜工期｜EF／名稱／LS｜TF·FF｜LF），箭線標關係+lag，要徑驅動關係紅色加粗
- **甘特圖**：SVG，要徑紅、基準 ghost bar、進度填滿、浮時延伸、里程碑菱形、資料日期線，可縮放
- **條件狀態即時調整**：實際開始/完成、完成%、剩餘工期、工期變更；延誤情境模擬（選工項加延誤天數看完工日與要徑變化，不改原始資料、可還原）
- **台灣慣例欄位**：WBS、作業代碼、權重%（S 曲線）、基準版次、實際開始/完成、完成%、剩餘工期、預定/實際進度%、落後事由、可歸責別、展延天數、是否影響要徑；浮時歸屬說明（總浮時為專案整體寬裕時間，契約未另訂者不專屬任一方）
- **里程碑、基準 snapshot 與比較**：基準版次快照、開始/完成/工期 variance 表
- **S 曲線**：依權重累計預定% vs 實際%（資料日期止）
- **匯入/匯出**：CSV、JSON、MS Project XML（MSPDI）子集（Tasks/WBS/工期/里程碑/PredecessorLink/lag；匯入後重跑 CPM，無法對應欄位列 warnings；工期以每日 8 工時換算）
- **雙語介面**：繁體中文 / English 即時切換（字典式 i18n、localStorage、MutationObserver，含 placeholder/tooltip/alert/confirm；選項 value 與儲存資料不變）
- **範例庫**：6 類一鍵載入示範網圖（污水處理廠、建築物、橋樑、河川護岸、下水道管網、道路），皆依公開資料建構並標明來源與「非機關正式網圖」，工項雙語名稱
- **持久化**：後端 JSON（`data/project.json`，固定檔名防路徑穿越、原子寫入、2MB 上限、結構驗證）

## 查詢結論（設計依據）

國外參考僅借鑑設計、不複製程式碼：GanttProject/OpenProject（GPL-3.0）、LibrePlan（AGPL）、ProjectLibre（CPAL）、MPXJ（LGPL）授權不適合直接納入 MIT 專案；Frappe Gantt / jsGanttImproved（MIT）無 CPM 核心；DHTMLX Community v10+（MIT）的要徑功能屬 PRO。因此本專案以 Rust 自建 CPM 引擎、自繪 SVG 甘特/網圖，並自行實作 MS Project XML（MSPDI）子集匯入匯出，不依賴外部圖表庫/CDN，離線可用。

CPM 關係統一轉開始時間限制（F=S+D）：FS: Ss≥Fp+lag；SS: Ss≥Sp+lag；FF: Ss≥Fp+lag−Ds；SF: Ss≥Sp+lag−Ds。

## 範例來源與驗證

公開網路無可直接引用之完整施工網圖（曾文南化聯通管 A3 標半月報告附件有網狀圖，但為掃描圖面、關係不可靠轉錄）。內建範例依公開結構建構並明確標明「**依公開資料建構之示範，非機關正式網圖**」（`is_synthetic=true`，附 `source` 欄位與來源連結）：

- 污水處理廠第一期新建（32 工項含開工/竣工驗收里程碑），骨架參考內政部國土管理署公開之桃園污水下水道 BOT 興建執行計畫書（第一期 50,000 CMD、約 3 年）：<https://www.nlma.gov.tw/ch/titlelist/latestnews/15984>
- 進度管理欄位與定義參考公共工程施工綱要規範第 01103 章「進度管理」（國土管理署施工綱要一般規定）：<https://www.nlma.gov.tw/ch/titlelist/embedded/15188>

建置時 CPM 實算校準結果（亦為 `cargo test` 迴歸基準）：

- **總工期 1050 天**（2026-01-01 開工 → 2028-11-16 完工），關係 55 條（FS 40 / SS 11 / FF 4，約 73%/20%/7%），含 FS+28 養護、負 lag（B100 整地 FS−30 搭接細設）各一處以上
- **要徑（15 項）**：A100 開工 → A110 細部設計送審 → B100 整地 → B110 基樁 → C120 生物反應池池槽 → D100 防水及試水 → F120 生物反應機械安裝 → F160 電氣安裝 → F170 儀控安裝校正 → G110 單機試運轉 → G120 清水聯動 → G130 進水培養 → G140 性能驗證 → G150 缺失改善 → H100 竣工驗收
- **近要徑**：E100 機械設備採購 TF=30 天、G100 管閥試驗 TF=15 天；**明顯浮時路徑**：C160 管理中心 TF=285 天
- 資料日期 2027-02-25（第 420 天）示範實際進度：預定 52.2%、實際（權重）47.0%、差異 −5.2%
- 延誤模擬驗證：C120 +30 天 → 完工 +30 天（2028-12-16）；C160 +100 天 → 完工不變（浮時吸收）

### 範例庫（6 範例，UI 一鍵載入切換）

v1.1.0 新增建築物、橋樑、河川護岸、下水道管網、道路五類範例，連同原污水處理廠共 6 範例。每一範例皆**依公開資料建構之示範，非機關正式網圖**（`is_synthetic=true`），工項結構依下表公開來源，工期、前置關係（FS/SS/FF/SF+lag）與示範進度為示範建構，工項名稱雙語（繁中/English），權重合計 100%。下表工項數/關係數/總工期與下列要徑為 CPM 實算結果，亦為 `cargo test` 迴歸基準（開工日皆 2026-01-01）：

| 範例 | 工項數 | 關係數 | 總工期（天） | 公開來源 |
|---|---|---|---|---|
| 污水處理廠 | 32 | 55 | 1050 | [來源](https://www.nlma.gov.tw/ch/titlelist/latestnews/15984) |
| 建築物（學生宿舍統包） | 25 | 42 | 945 | [來源](https://ga.ntu.edu.tw/main_ch/fileRename/fileRename.aspx?uid=40&fid=8188&kid=2&site_id=5) |
| 橋樑（LNG 棧橋） | 22 | 34 | 896 | [來源](http://www.twce.org.tw/modules/freecontent/include.php?fname=twce/paper/1475/3-1.htm) |
| 河川護岸（月眉護岸） | 19 | 28 | 495 | [來源](https://www-ws.wra.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDIxL3JlbGZpbGUvMC8xODgzMi8zOTU5MmYyMC03MzJkLTQ5MDAtYmQxNy0xMzA4NzE0OWI4ODcucGRm&n=Mi005pa95bel6KiI55WrLnBkZg%3d%3d) |
| 下水道管網（污水主幹管） | 20 | 32 | 675 | [來源](https://wrb.kcg.gov.tw/ConstructionResultsDetail.aspx?Cond=8eec1267-9701-4946-808a-31d0fd43970b) |
| 道路（新闢道路） | 21 | 34 | 598 | [來源](https://ws.thb.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDY4L3JlbGZpbGUvMTI3NTEvNDExMi8yNWI2YTM5ZC0xMjc2LTQyNzMtYjFkOS01NWVkNTE0YWNlMmMucGRm&n=5Y%2BwMjfnlLLnt5rlu7bkvLjkuIDmqJnmlrDlu7rlt6XnqIsxMTXlubQ25pyI5qqi5qC45pyI5aCxLnBkZg%3D%3D) |

要徑（依 ES 排序）：

- **污水處理廠（1050 天）**：A100 開工 → A110 細部設計送審 → B100 整地 → B110 基樁 → C120 生物反應池池槽 → D100 防水及試水 → F120 生物反應機械安裝 → F160 電氣安裝 → F170 儀控安裝校正 → G110 單機試運轉 → G120 清水聯動 → G130 進水培養 → G140 性能驗證 → G150 缺失改善 → H100 竣工驗收
- **建築物（學生宿舍統包）（945 天，完工 2028-08-03）**：A100 開工里程碑 → A110 細部設計及建照申請 → B100 假設工程及圍籬 → B110 擋土壁工程 → B120 基樁工程 → B130 地下室開挖及支撐 → C100 地下結構體 → C110 地上結構體（低樓層） → C120 地上結構體（高樓層） → D100 外牆及帷幕牆 → D110 室內裝修工程 → E130 空調及弱電工程 → G100 機電測試及調整 → G110 消防及使用執照查驗 → G120 缺失改善 → H100 竣工驗收里程碑
- **橋樑（LNG 棧橋）（896 天，完工 2028-06-15）**：A100 開工里程碑 → A110 細部設計及施工計畫 → B100 施工便橋 → B110 基樁打設 → B120 樁帽圍堰工程 → C100 基礎工程 → C110 墩柱工程 → C120 帽梁工程 → D110 上部結構吊裝 → D120 橋面版工程 → E110 護欄工程 → E100 伸縮縫工程 → G100 載重試驗及檢測 → G110 缺失改善 → H100 竣工驗收里程碑
- **河川護岸（月眉護岸）（495 天，完工 2027-05-11）**：A100 開工里程碑 → A110 測量放樣及施工計畫 → A120 施工便道及假設工程 → B100 土方開挖 → B110 圍堰及導排水 → C100 混凝土基礎 → C110 襯排塊石 → C120 拋石工程 → C140 混凝土塊吊放 → D100 護岸回填及整坡 → D110 排水溝及涵管 → D120 防汛道路 → F100 竣工測量及檢測 → F110 缺失改善 → H100 竣工驗收里程碑
- **下水道管網（污水主幹管）（675 天，完工 2027-11-07）**：A100 開工里程碑 → A110 管線調查及試挖 → B100 工作井擋土開挖 → C100 潛盾機組裝及試運轉 → C110 潛盾掘進及環片組裝 → D100 人孔施作 → D110 截流設施工程 → E110 銜接既有管線 → G100 CCTV 檢視及水密試驗 → G110 缺失改善 → H100 竣工驗收里程碑
- **道路（新闢道路）（598 天，完工 2027-08-22）**：A100 開工里程碑 → A110 測量放樣及施工計畫 → A120 清除及掘除 → B100 軟弱地盤改良 → B110 路堤填築及壓實 → D100 級配底層 → D110 瀝青鋪面（基層） → D120 瀝青鋪面（面層） → E100 護欄工程 → E110 標線及標誌 → G100 通車前查驗及試驗 → G110 缺失改善 → H100 竣工驗收里程碑

## API

```bash
curl http://127.0.0.1:8910/api/health
curl http://127.0.0.1:8910/api/examples         # 範例庫清單（6 範例：工項/關係/總工期/要徑/來源）
curl "http://127.0.0.1:8910/api/example?id=building"  # 指定範例 + CPM 結果（id: wastewater|building|bridge|river|sewer|road，省略=wastewater）
curl http://127.0.0.1:8910/api/project          # 讀取存檔（無存檔回示範）
curl -X PUT http://127.0.0.1:8910/api/project -H 'content-type: application/json' -d @project.json
curl -X POST http://127.0.0.1:8910/api/cpm -H 'content-type: application/json' \
  -d '{"project": {...}, "threshold": 0, "delays": {"C120": 30}}'
curl -X POST http://127.0.0.1:8910/api/import -H 'content-type: application/json' \
  -d '{"format": "csv|json|xml", "content": "..."}'
curl -X POST http://127.0.0.1:8910/api/export -H 'content-type: application/json' \
  -d '{"format": "csv|json|xml", "project": {...}}'
```

## Telegram 查詢與推播範例

[`telegram/`](telegram/) 提供標準函式庫 Python Bot 範例：`/status`、`/examples`、`/example`、`/project`、`/tasks` 指令查詢與工項變更訂閱推播。token 只走環境變數、chat id 白名單，詳見 [telegram/README.md](telegram/README.md)。

## 建置與執行

```bash
cargo build --release
./target/release/taiwan-construction-network
# 開啟 http://127.0.0.1:8910
cargo test   # CPM 手算案例（四種關係）、cycle 偵測、範例要徑迴歸、CSV/MSPDI roundtrip
```

環境變數：`PORT`（預設 8910）、`DATA_DIR`（預設 `data`）、`IDLE_TIMEOUT_SECS`（預設 600，設 0 停用閒置自動停）。

## systemd socket activation（閒置自動停）

程式支援 systemd socket activation（無額外依賴）：由 `taiwan-construction-network.socket` 常駐監聽 `127.0.0.1:8910`，第一個連線才喚醒 service（fd 3 傳入 listening socket）；閒置超過 `IDLE_TIMEOUT_SECS` 秒（service 預設 600）自行 exit 0。unit 範例在 [`systemd/`](systemd/)（路徑為作者機器佈局，複製後請改 ExecStart / WorkingDirectory）：

```bash
cp systemd/taiwan-construction-network.service systemd/taiwan-construction-network.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-construction-network.service
systemctl --user enable --now taiwan-construction-network.socket
curl http://127.0.0.1:8910/
```

## 記憶體分配器

全域分配器採 [mimalloc](https://github.com/microsoft/mimalloc)（feature `mimalloc`，預設啟用）；`cargo build --release --no-default-features` 可改回系統分配器。小型服務建議 `MIMALLOC_ARENA_EAGER_COMMIT=0 MIMALLOC_PURGE_DELAY=0` 降低閒置 RSS（unit 範例已設定）。

## 限制

- 工期以日曆天計，未含工作日曆、假日與天候停工；正式排程應依契約工期計算方式（日曆天／工作天／限期完成）另行換算
- MS Project XML 為子集：資源、行事曆、限制日期、基準、權重與落後事由不匯入匯出，無法對應欄位列 warnings
- S 曲線實際線依實際開始日至資料日期與完成%推估，非逐日實績
- 單機單專案存檔（`data/project.json`），無多使用者與權限控管，僅綁 127.0.0.1

---

## English

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-construction-network)](https://github.com/thorughbred78ai-svg/taiwan-construction-network/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-construction-network.git && cd taiwan-construction-network && cargo run --release`, then open <http://127.0.0.1:8910>. Prebuilt binary (Linux x86_64) in [Releases](https://github.com/thorughbred78ai-svg/taiwan-construction-network/releases).

Creator: HHHuang. License: MIT OR Apache-2.0 (see LICENSE). **Unofficial tool, not affiliated with any agency; results require supervisor and agency approval and must not be the sole basis for extension, delay or responsibility determinations.**

A single Rust axum service (binds `127.0.0.1:8910`, front end embedded in the binary, no external chart library/CDN, works offline, no API key) with a self-built Critical Path Method (CPM) engine and self-drawn SVG network/Gantt charts:

- **CPM engine**: AON nodes; FS/SS/FF/SF relations with lag (including negative lag and FS+28 curing) unified as start-time constraints; Kahn topological sort with concrete cycle-path reporting; forward ES/EF, backward LS/LF, total float TF=LS−ES, free float as the minimum slack over successor relations; critical = TF ≤ threshold (adjustable, default 0) with driving-predecessor marking; zero-duration milestones
- **Activity editing**: add/delete/edit activities, durations and predecessors (`CODE:FS+28`, semicolon-separated) with instant recalculation and red critical highlighting
- **Network diagram**: SVG AON nodes (ES | duration | EF / name / LS | TF·FF | LF), arrows labelled with relation + lag, critical driving relations thick red
- **Gantt chart**: SVG, red critical bars, baseline ghost bars, progress fill, float extension, milestone diamonds, data-date line, zoomable
- **Live status adjustment**: actual start/finish, % complete, remaining duration, duration changes; delay scenario simulation (add delay days to an activity and see finish/critical-path changes without modifying the original data; clearable)
- **Taiwan practice fields**: WBS, activity code, weight % (S-curve), baseline revision, actual start/finish, % complete, remaining duration, planned/actual %, delay reason, responsibility, extension days, affects-critical-path flag; float-ownership note (total float is project-wide leeway and, unless the contract states otherwise, belongs to neither party exclusively)
- **Milestones, baseline snapshots & variance**: revision snapshots with start/finish/duration variance table
- **S-curve**: weighted cumulative planned % vs actual % (up to the data date)
- **Import/export**: CSV, JSON and an MS Project XML (MSPDI) subset (Tasks/WBS/duration/milestone/PredecessorLink/lag; CPM re-runs after import, unmapped fields reported as warnings; durations converted at 8 working hours/day)
- **Bilingual UI**: Traditional Chinese / English instant switching (dictionary i18n, localStorage, MutationObserver, including placeholder/tooltip/alert/confirm; option values and stored data unchanged)
- **Example library**: 6 one-click demonstration networks (wastewater treatment plant, building, bridge, river revetment, sewer network, road), each constructed from public information with its source cited and labelled "not an official agency network", with bilingual activity names
- **Persistence**: backend JSON (`data/project.json`, fixed filename against path traversal, atomic write, 2 MB cap, structural validation)

## Research conclusions (design basis)

Foreign references informed the design only; no code was copied. GanttProject/OpenProject (GPL-3.0), LibrePlan (AGPL), ProjectLibre (CPAL) and MPXJ (LGPL) licences do not fit an MIT project; Frappe Gantt / jsGanttImproved (MIT) have no CPM core; DHTMLX Community v10+ (MIT) keeps the critical path in PRO. Hence the CPM engine, SVG Gantt/network rendering and the MS Project XML (MSPDI) subset import/export are implemented here from scratch, with no external chart library/CDN, so it works offline.

Relations are unified as start-time constraints (F=S+D): FS: Ss≥Fp+lag; SS: Ss≥Sp+lag; FF: Ss≥Fp+lag−Ds; SF: Ss≥Sp+lag−Ds.

## Example sources & verification

No complete construction network diagram is publicly available for direct citation (the Zengwen–Nanhua pipeline A3 semi-monthly report contains a scanned network figure whose relations cannot be transcribed reliably). The built-in example is constructed from public structure and clearly labelled "**demonstration constructed from public information; not an official agency network**" (`is_synthetic=true`, with `source` field and source links):

- Wastewater treatment plant Phase 1 (32 activities including commencement/completion milestones), structure referencing the NLMA-published Taoyuan sewerage BOT construction execution plan (Phase 1, 50,000 CMD, about 3 years): <https://www.nlma.gov.tw/ch/titlelist/latestnews/15984>
- Schedule-management fields and definitions referencing Chapter 01103 "Schedule Management" of the public-works construction specification guidelines (NLMA general provisions): <https://www.nlma.gov.tw/ch/titlelist/embedded/15188>

CPM calibration at build time (also the `cargo test` regression baseline):

- **Total duration 1050 days** (2026-01-01 start → 2028-11-16 finish), 55 relations (FS 40 / SS 11 / FF 4, about 73%/20%/7%), including FS+28 curing and a negative lag (B100 grading FS−30 overlapping detailed design)
- **Critical path (15 activities)**: A100 commencement → A110 detailed design → B100 grading → B110 piles → C120 bioreactor structure → D100 waterproofing & water test → F120 bioreactor mechanical installation → F160 electrical installation → F170 instrumentation calibration → G110 individual test run → G120 clean-water integrated run → G130 seeding & acclimation → G140 performance verification → G150 defect rectification → H100 completion & acceptance
- **Near-critical**: E100 mechanical procurement TF=30 days, G100 piping & valve testing TF=15 days; **clear float**: C160 administration building TF=285 days
- Illustrative actuals at data date 2027-02-25 (day 420): planned 52.2%, actual (weighted) 47.0%, variance −5.2%
- Delay simulation checks: C120 +30 days → finish +30 days (2028-12-16); C160 +100 days → finish unchanged (absorbed by float)

### Example library (6 examples, one-click loading in the UI)

v1.1.0 adds building, bridge, river revetment, sewer network and road examples, for 6 in total with the original wastewater treatment plant. Every example is a **demonstration constructed from public information; not an official agency network** (`is_synthetic=true`): activity structure follows the public source below, while durations, predecessor relations (FS/SS/FF/SF + lag) and illustrative progress are constructed for demonstration. Activity names are bilingual (Traditional Chinese / English) and weights sum to 100%. Activity/relation counts, durations and critical paths below are CPM-computed and are also the `cargo test` regression baseline (all start 2026-01-01):

| Example | Activities | Relations | Duration (days) | Public source |
|---|---|---|---|---|
| Wastewater treatment plant | 32 | 55 | 1050 | [Source](https://www.nlma.gov.tw/ch/titlelist/latestnews/15984) |
| Building (student dormitory design-build) | 25 | 42 | 945 | [Source](https://ga.ntu.edu.tw/main_ch/fileRename/fileRename.aspx?uid=40&fid=8188&kid=2&site_id=5) |
| Bridge (LNG trestle) | 22 | 34 | 896 | [Source](http://www.twce.org.tw/modules/freecontent/include.php?fname=twce/paper/1475/3-1.htm) |
| River revetment (Yuemei) | 19 | 28 | 495 | [Source](https://www-ws.wra.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDIxL3JlbGZpbGUvMC8xODgzMi8zOTU5MmYyMC03MzJkLTQ5MDAtYmQxNy0xMzA4NzE0OWI4ODcucGRm&n=Mi005pa95bel6KiI55WrLnBkZg%3d%3d) |
| Sewer network (trunk sewer) | 20 | 32 | 675 | [Source](https://wrb.kcg.gov.tw/ConstructionResultsDetail.aspx?Cond=8eec1267-9701-4946-808a-31d0fd43970b) |
| Road (new road) | 21 | 34 | 598 | [Source](https://ws.thb.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDY4L3JlbGZpbGUvMTI3NTEvNDExMi8yNWI2YTM5ZC0xMjc2LTQyNzMtYjFkOS01NWVkNTE0YWNlMmMucGRm&n=5Y%2BwMjfnlLLnt5rlu7bkvLjkuIDmqJnmlrDlu7rlt6XnqIsxMTXlubQ25pyI5qqi5qC45pyI5aCxLnBkZg%3D%3D) |

Critical paths (in ES order):

- **Wastewater treatment plant (1050 days)**: A100 commencement → A110 detailed design → B100 grading → B110 piles → C120 bioreactor structure → D100 waterproofing & water test → F120 bioreactor mechanical installation → F160 electrical installation → F170 instrumentation calibration → G110 individual test run → G120 clean-water integrated run → G130 seeding & acclimation → G140 performance verification → G150 defect rectification → H100 completion & acceptance
- **Building (student dormitory design-build) (945 days, finish 2028-08-03)**: A100 Commencement milestone → A110 Detailed design and building permit → B100 Temporary works and hoarding → B110 Earth retention wall → B120 Pile foundation → B130 Basement excavation and strutting → C100 Basement structure → C110 Superstructure (lower floors) → C120 Superstructure (upper floors) → D100 Exterior wall and curtain wall → D110 Interior fit-out → E130 HVAC and low-voltage systems → G100 MEP testing and commissioning → G110 Fire inspection and occupancy permit → G120 Defect rectification → H100 Completion and acceptance milestone
- **Bridge (LNG trestle) (896 days, finish 2028-06-15)**: A100 Commencement milestone → A110 Detailed design and construction plan → B100 Temporary access bridge → B110 Pile driving → B120 Pile-cap cofferdam → C100 Foundation works → C110 Pier columns → C120 Pier cap beams → D110 Superstructure erection → D120 Bridge deck slab → E110 Parapets and railings → E100 Expansion joints → G100 Load testing and inspection → G110 Defect rectification → H100 Completion and acceptance milestone
- **River revetment (Yuemei) (495 days, finish 2027-05-11)**: A100 Commencement milestone → A110 Survey setting-out and construction plan → A120 Access road and temporary works → B100 Earth excavation → B110 Cofferdam and flow diversion → C100 Concrete foundation → C110 Pitched stone revetment → C120 Riprap placement → C140 Concrete block placement → D100 Revetment backfill and slope trimming → D110 Drainage ditches and culverts → D120 Flood-access road → F100 As-built survey and testing → F110 Defect rectification → H100 Completion and acceptance milestone
- **Sewer network (trunk sewer) (675 days, finish 2027-11-07)**: A100 Commencement milestone → A110 Utility investigation and trial pits → B100 Working shaft retention and excavation → C100 Shield machine assembly and trial run → C110 Shield tunnelling and segment erection → D100 Manhole construction → D110 Interception facilities → E110 Connection to existing sewers → G100 CCTV inspection and watertightness test → G110 Defect rectification → H100 Completion and acceptance milestone
- **Road (new road) (598 days, finish 2027-08-22)**: A100 Commencement milestone → A110 Survey setting-out and construction plan → A120 Clearing and grubbing → B100 Soft ground improvement → B110 Embankment fill and compaction → D100 Graded aggregate base → D110 Asphalt paving (binder course) → D120 Asphalt paving (surface course) → E100 Guardrails → E110 Road markings and signs → G100 Pre-opening inspection and testing → G110 Defect rectification → H100 Completion and acceptance milestone

## API

```bash
curl http://127.0.0.1:8910/api/health
curl http://127.0.0.1:8910/api/examples         # example library catalogue (6 examples: activities/relations/duration/critical path/source)
curl "http://127.0.0.1:8910/api/example?id=building"  # one example + CPM result (id: wastewater|building|bridge|river|sewer|road; omitted = wastewater)
curl http://127.0.0.1:8910/api/project          # load saved project (demonstration if none)
curl -X PUT http://127.0.0.1:8910/api/project -H 'content-type: application/json' -d @project.json
curl -X POST http://127.0.0.1:8910/api/cpm -H 'content-type: application/json' \
  -d '{"project": {...}, "threshold": 0, "delays": {"C120": 30}}'
curl -X POST http://127.0.0.1:8910/api/import -H 'content-type: application/json' \
  -d '{"format": "csv|json|xml", "content": "..."}'
curl -X POST http://127.0.0.1:8910/api/export -H 'content-type: application/json' \
  -d '{"format": "csv|json|xml", "project": {...}}'
```

## Telegram query & push example

[`telegram/`](telegram/) contains a standard-library Python bot example: `/status`, `/examples`, `/example`, `/project`, `/tasks` queries plus task-change subscription pushes. Token via environment only, chat-ID allow-list; see [telegram/README.md](telegram/README.md).

## Build & run

```bash
cargo build --release
./target/release/taiwan-construction-network
# open http://127.0.0.1:8910
cargo test   # hand-calculated CPM case (all four relations), cycle detection, example regression, CSV/MSPDI roundtrips
```

Environment: `PORT` (default 8910), `DATA_DIR` (default `data`), `IDLE_TIMEOUT_SECS` (default 600; 0 disables idle auto-exit).

## systemd socket activation (idle auto-stop)

Supports systemd socket activation with no extra dependencies: `taiwan-construction-network.socket` listens on `127.0.0.1:8910` and wakes the service on first connection (listening socket passed as fd 3); the service exits after `IDLE_TIMEOUT_SECS` idle seconds (600 in the unit). Example units in [`systemd/`](systemd/) (paths reflect the author's machine; adjust ExecStart / WorkingDirectory):

```bash
cp systemd/taiwan-construction-network.service systemd/taiwan-construction-network.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-construction-network.service
systemctl --user enable --now taiwan-construction-network.socket
curl http://127.0.0.1:8910/
```

## Allocator

Global allocator is [mimalloc](https://github.com/microsoft/mimalloc) (feature `mimalloc`, on by default); `cargo build --release --no-default-features` falls back to the system allocator. For small services `MIMALLOC_ARENA_EAGER_COMMIT=0 MIMALLOC_PURGE_DELAY=0` lowers idle RSS (already set in the unit example).

## Limitations

- Durations are calendar days without work calendars, holidays or weather stoppages; convert per the contract duration basis (calendar days / working days / fixed completion date) for formal scheduling
- MS Project XML is a subset: resources, calendars, date constraints, baselines, weights and delay reasons are not carried; unmapped fields are reported as warnings
- The actual S-curve is estimated from actual start to data date and % complete, not daily records
- Single-machine, single-project storage (`data/project.json`), no multi-user access control, binds 127.0.0.1 only

<!-- related-projects -->
## AI Agent / Skill / MCP

AI Agent 使用說明見 [SKILL.md](SKILL.md)（用途、觸發時機、端點表、curl 範例、限制與安全）；完整 API 說明見 [docs/API.md](docs/API.md)；MCP 調用方式（本 repo 未內建 MCP server，以 HTTP 呼叫或通用 wrapper 映射）見 [mcp/README.md](mcp/README.md)。服務本機位址 `http://127.0.0.1:8910`，呼叫前先 `curl http://127.0.0.1:8910/api/health`。

For AI agents: see [SKILL.md](SKILL.md), [docs/API.md](docs/API.md), and [mcp/README.md](mcp/README.md) (no built-in MCP server; call the local HTTP API at `http://127.0.0.1:8910` or map it with a generic wrapper).

## 相關專案 / Related projects

- 台灣水資源開放系列入口 / Taiwan Water Open Series portal: https://github.com/thorughbred78ai-svg/taiwan-water-open-series
- 全部公開專案 / All public projects: https://github.com/thorughbred78ai-svg?tab=repositories
- 創作者 / Creator: HHHuang（MIT License）

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

## Batch C flagship parity / 旗艦比照改版 (2026-12-31, unreleased / 未發布)

- 日夜主題：Primer 色票 + Linear 字體/圓角/陰影，右下角切換鈕（附加 CSS/JS，
  不改原版面結構與操作），localStorage `hhhuang-theme`，預設跟隨系統。
  Day/night Primer+Linear theme via additive CSS/JS; original layout/operations unchanged.
- 六語 UI（部分翻譯）：繁體中文/English/日本語/한국어/Français/Deutsch，
  僅 AI 狀態卡與主要文案；未譯內容維持繁中/英文並如實標示。README 另有
  ja/ko/fr/de 摘要存根（非全文）。Six-language UI is partial, labelled honestly.
- 本機 AI 狀態卡：`GET /api/ai/status`、`POST /api/ai/start|stop`（僅切換本服務
  AI 閘門，不啟停共用 Ollama）；負載/溫度自動降載（≥85°C 小模型、≥90°C 延後
  推論且不升級雲端）；讀不到負載/溫度 = `cannot_judge`，不代表閒置/安全。
  AI 輸出需專家最終判斷，不取代專業判斷。
- 證據/PMTiles 標示：`GET /api/evidence` 公布證據類別（observed/satellite/
  model/registry/statistics/cannot_judge）；本套非 GIS 圖磚服務，PMTiles 不適用，明示 cannot_judge，不假造。
- 離線行為：本機服務（127.0.0.1:8910）可離線啟動；CDN/圖磚/上游即時資料
  需連網，斷網時可能空白、缺漏或過期，不得視為即時或安全結論
  （cannot_judge ≠ 安全）。未提供 service worker（除非本套另有說明）。
  Offline: local service starts offline; CDN/tiles/upstream data need connectivity.
- 截圖：docs/screenshot.png（本批以本機 headless Chromium 重拍，見 FLAGSHIP-PARITY）。
- 授權/作者：MIT · HHHuang。無密鑰、無個資；金鑰一律由使用者本機填入。

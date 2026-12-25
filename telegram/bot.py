#!/usr/bin/env python3
"""Telegram query/push example for taiwan-construction-network.

Standard library only. The bot token is read from the environment and is
never stored in this repository. Only chat IDs listed in
TELEGRAM_ALLOWED_CHAT_IDS may query data or subscribe to pushes;
unauthorized chats can only use /id.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

API_BASE = os.environ.get("CONSTRUCTION_API_BASE", "http://127.0.0.1:8910").rstrip("/")
STATE_PATH = Path(os.environ.get(
    "TELEGRAM_STATE_PATH",
    str(Path(__file__).resolve().parent / "telegram_subscriptions.json"),
))
PUSH_INTERVAL_SECS = int(os.environ.get("TELEGRAM_PUSH_INTERVAL_SECS", "1800"))
MAX_MESSAGE = 3900
PUSH_HEADING = "🔔 施工網圖工項更新（{scope}）"

HELP = '台灣公共工程施工網圖管控 / Taiwan construction network (CPM)\n/status - 平台狀態與目前專案\n/examples - 範例庫（總工期/要徑）\n/example [id] - 指定範例 CPM 結果（wastewater|building|bridge|river|sewer|road）\n/project - 目前專案（存檔或示範）工項概況\n/critical - 目前專案要徑工項（依範例 CPM 對照請用 /example）\n/tasks [關鍵字] - 目前專案工項查詢\n/subscribe [關鍵字] - 訂閱目前專案工項新增/變更推播\n/unsubscribe - 取消訂閱\n/subscriptions - 查看訂閱\n/id - 顯示 chat id（設定白名單用）\n也可直接輸入：狀態、範例、專案、要徑\n範例為公開資料建構之示範，非機關正式網圖。'
ALIASES = {'狀態': '/status', '範例': '/examples', '專案': '/project', '要徑': '/critical'}


def allowed_chat_ids() -> set[str]:
    raw = os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS", "")
    return {part.strip() for part in raw.split(",") if part.strip()}


def is_authorized(chat_id: Any) -> bool:
    return str(chat_id) in allowed_chat_ids()


def api_get(path: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
    url = API_BASE + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={"Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode("utf-8"))


def api_post(path: str, payload: dict[str, Any]) -> dict[str, Any]:
    req = urllib.request.Request(
        API_BASE + path,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json", "Accept": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode("utf-8"))


def clip(text: str) -> str:
    return text if len(text) <= MAX_MESSAGE else text[: MAX_MESSAGE - 20] + "\n…（已截斷）"


def fingerprint(value: Any) -> str:
    raw = json.dumps(value, ensure_ascii=False, sort_keys=True, default=str)
    return hashlib.sha256(raw.encode("utf-8")).hexdigest()[:16]


def contains(keyword: str, *texts: Any) -> bool:
    if not keyword:
        return True
    needle = keyword.lower()
    return any(needle in str(t or "").lower() for t in texts)


def format_items(items: list[dict[str, Any]], heading: str, limit: int = 5) -> str:
    if not items:
        return f"{heading}\n查無符合項目。"
    body = "\n\n".join(str(item.get("body") or item.get("title") or "") for item in items[:limit])
    return clip(f"{heading}（共 {len(items)} 筆，顯示 {min(limit, len(items))} 筆）\n\n{body}")

def current_project() -> tuple[dict[str, Any], bool]:
    data = api_get("/api/project")
    return data.get("project") or {}, bool(data.get("saved"))


def format_status() -> str:
    h = api_get("/api/health")
    project, saved = current_project()
    return (
        "🏗️ 施工網圖平台狀態\n"
        f"服務：{h.get('service')} {h.get('version')}（{h.get('status')}）\n"
        f"目前專案：{project.get('name')}（{'已存檔' if saved else '示範，未存檔'}）\n"
        f"工項：{len(project.get('tasks') or [])}｜開工：{project.get('start_date')}｜"
        f"資料日：{project.get('data_date')}｜基準：{project.get('baseline_rev')}"
    )


def task_item(t: dict[str, Any]) -> dict[str, Any]:
    preds = "、".join(str(p.get("code")) for p in t.get("preds") or []) or "無"
    body = (
        f"🧱 {t.get('code')} {t.get('name')}{'（里程碑）' if t.get('milestone') else ''}\n"
        f"工期：{t.get('duration')} 天｜進度：{t.get('percent')}%｜剩餘：{t.get('remaining')} 天\n"
        f"前置：{preds}"
        + (f"\n延遲：{t['delay_reason']}" if t.get("delay_reason") else "")
    )
    return {"id": "task:" + fingerprint(t), "body": body}


def matching_items(keyword: str = "") -> list[dict[str, Any]]:
    project, _ = current_project()
    return [task_item(t) for t in project.get("tasks") or []
            if contains(keyword, t.get("code"), t.get("name"), t.get("name_en"), t.get("wbs"))]


def handle_command(command: str, arg: str) -> str | None:
    if command == "/status":
        return format_status()
    if command == "/examples":
        items = [{
            "id": str(e.get("id")),
            "body": (f"🧪 {e.get('id')}：{e.get('name')}\n"
                     f"工項 {e.get('task_count')}｜關係 {e.get('relation_count')}｜"
                     f"總工期 {e.get('duration')} 天｜完工 {e.get('finish_date')}｜"
                     f"要徑 {len(e.get('critical_path') or [])} 項"),
        } for e in api_get("/api/examples").get("examples", [])]
        return format_items(items, "🧪 範例庫（/example <id> 看要徑）", limit=10)
    if command == "/example":
        data = api_get("/api/example", {"id": arg} if arg else None)
        project, cpm = data.get("project") or {}, data.get("cpm") or {}
        path = " → ".join(str(c) for c in cpm.get("critical_path") or [])
        return clip(
            f"🧪 {project.get('name')}\n"
            f"總工期：{cpm.get('duration')} 天｜完工：{cpm.get('finish_date')}｜"
            f"工項：{len(project.get('tasks') or [])}\n要徑：{path}\n"
            "範例為公開資料建構之示範，非機關正式網圖。")
    if command == "/project":
        project, saved = current_project()
        tasks = project.get("tasks") or []
        done = sum(1 for t in tasks if float(t.get("percent") or 0) >= 100)
        return (
            f"🏗️ {project.get('name')}\n"
            f"{'已存檔' if saved else '示範資料（未存檔）'}｜開工 {project.get('start_date')}｜"
            f"資料日 {project.get('data_date')}｜基準 {project.get('baseline_rev')}\n"
            f"工項 {len(tasks)}（完成 {done}）")
    if command == "/critical":
        project, _ = current_project()
        tasks = project.get("tasks") or []
        milestones = [t for t in tasks if t.get("milestone")]
        open_tasks = [t for t in tasks if float(t.get("percent") or 0) < 100]
        items = [task_item(t) for t in (milestones + open_tasks[:5])]
        return format_items(items, "🎯 里程碑與未完成工項（要徑請用 /example <id>）", limit=10)
    if command == "/tasks":
        return format_items(matching_items(arg), f"🧱 工項{('：' + arg) if arg else ''}")
    return None


def dry_run_text() -> str:
    return format_status() + "\n\n" + str(handle_command("/examples", ""))


def load_state() -> dict[str, Any]:
    if not STATE_PATH.exists():
        return {"subscriptions": {}}
    try:
        data = json.loads(STATE_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {"subscriptions": {}}
    if not isinstance(data.get("subscriptions"), dict):
        data["subscriptions"] = {}
    return data


def save_state(state: dict[str, Any]) -> None:
    STATE_PATH.parent.mkdir(parents=True, exist_ok=True)
    tmp = STATE_PATH.with_suffix(STATE_PATH.suffix + ".tmp")
    tmp.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")
    tmp.replace(STATE_PATH)


def subscribe(chat_id: Any, keyword: str, state: dict[str, Any]) -> str:
    items = matching_items(keyword)
    state["subscriptions"][str(chat_id)] = {
        "keyword": keyword,
        "seen_ids": [str(item.get("id")) for item in items if item.get("id")],
    }
    save_state(state)
    scope = keyword or "全部"
    return f"已訂閱「{scope}」推播（目前 {len(items)} 筆作為基準，不補推舊資料；新增或變更時推播）。"


def new_push_messages(state: dict[str, Any]) -> list[tuple[str, str]]:
    """Return (chat_id, text) for new/changed matching items; updates state."""
    messages: list[tuple[str, str]] = []
    changed = False
    for chat_id, sub in list(state.get("subscriptions", {}).items()):
        keyword = str(sub.get("keyword") or "")
        items = matching_items(keyword)
        seen = set(sub.get("seen_ids") or [])
        fresh = [item for item in items if str(item.get("id")) not in seen]
        if fresh:
            messages.append((chat_id, format_items(
                fresh, PUSH_HEADING.format(scope=keyword or "全部"))))
        sub["seen_ids"] = [str(item.get("id")) for item in items if item.get("id")]
        changed = True
    if changed:
        save_state(state)
    return messages


def handle_text(chat_id: Any, text: str, state: dict[str, Any]) -> str:
    text = (text or "").strip()
    if text in {"/id", "id"}:
        return f"chat id: {chat_id}\n請將此值加入 TELEGRAM_ALLOWED_CHAT_IDS 後重新啟動。"
    if not is_authorized(chat_id):
        return "未授權的 chat。請先傳 /id，並由管理者加入白名單。"
    if text in ALIASES:
        text = ALIASES[text]
    parts = text.split(maxsplit=1)
    command = parts[0].split("@", 1)[0].lower() if parts else ""
    arg = parts[1].strip() if len(parts) > 1 else ""
    try:
        if command in {"/start", "/help"}:
            return HELP
        if command == "/subscribe":
            return subscribe(chat_id, arg, state)
        if command == "/unsubscribe":
            existed = state["subscriptions"].pop(str(chat_id), None) is not None
            save_state(state)
            return "已取消訂閱。" if existed else "目前沒有訂閱。"
        if command == "/subscriptions":
            sub = state["subscriptions"].get(str(chat_id))
            return f"目前訂閱：{sub.get('keyword') or '全部'}" if sub else "目前沒有訂閱。"
        result = handle_command(command, arg)
        if result is not None:
            return result
    except Exception as exc:  # keep bot alive; never echo token-bearing URLs
        return f"查詢失敗：{type(exc).__name__}。請確認本機平台已啟動（{API_BASE}）。"
    return HELP


class Telegram:
    def __init__(self, token: str):
        self.base = f"https://api.telegram.org/bot{token}"

    def call(self, method: str, payload: dict[str, Any]) -> dict[str, Any]:
        req = urllib.request.Request(
            f"{self.base}/{method}",
            data=json.dumps(payload).encode("utf-8"),
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(req, timeout=40) as resp:
            return json.loads(resp.read().decode("utf-8"))

    def send(self, chat_id: Any, text: str) -> None:
        self.call("sendMessage", {"chat_id": chat_id, "text": clip(text),
                                  "disable_web_page_preview": True})


def run_bot() -> int:
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    if not token:
        print("TELEGRAM_BOT_TOKEN is required", file=sys.stderr)
        return 2
    if not allowed_chat_ids():
        print("TELEGRAM_ALLOWED_CHAT_IDS is empty; only /id will answer", file=sys.stderr)
    tg = Telegram(token)
    state = load_state()
    offset = 0
    next_push = time.monotonic() + PUSH_INTERVAL_SECS
    while True:
        try:
            data = tg.call("getUpdates", {"offset": offset, "timeout": 5})
            for update in data.get("result", []):
                offset = max(offset, int(update.get("update_id", 0)) + 1)
                message = update.get("message") or {}
                chat_id = (message.get("chat") or {}).get("id")
                if chat_id is not None and message.get("text"):
                    tg.send(chat_id, handle_text(chat_id, message["text"], state))
            if time.monotonic() >= next_push:
                for chat_id, text in new_push_messages(state):
                    if is_authorized(chat_id):
                        tg.send(chat_id, text)
                next_push = time.monotonic() + PUSH_INTERVAL_SECS
        except KeyboardInterrupt:
            return 0
        except Exception as exc:
            print(f"polling error: {type(exc).__name__}", file=sys.stderr)
            time.sleep(5)


def self_test() -> int:
    os.environ["TELEGRAM_ALLOWED_CHAT_IDS"] = "123"
    state: dict[str, Any] = {"subscriptions": {}}
    assert "未授權" in handle_text(999, "/status", state)
    assert "123" in handle_text(123, "/id", state)
    assert "999" in handle_text(999, "/id", state)
    sample = [{"id": "a", "title": "示範", "body": "示範項目 body"}]
    assert "示範項目" in format_items(sample, "測試")
    # push dedup with a mocked source
    global matching_items
    original = matching_items
    try:
        matching_items = lambda keyword="": [  # noqa: E731
            {"id": "old", "body": "舊"}, {"id": "new", "body": "新項目"}]
        sub_state: dict[str, Any] = {"subscriptions": {"123": {"keyword": "", "seen_ids": ["old"]}}}
        import unittest.mock as mock
        with mock.patch(__name__ + ".save_state"):
            messages = new_push_messages(sub_state)
        assert len(messages) == 1 and "新項目" in messages[0][1]
        assert sub_state["subscriptions"]["123"]["seen_ids"] == ["old", "new"]
    finally:
        matching_items = original
    print("self-test ok")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="offline logic test")
    parser.add_argument("--dry-run", action="store_true",
                        help="query local API and print, no Telegram")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if args.dry_run:
        print(dry_run_text())
        return 0
    return run_bot()


if __name__ == "__main__":
    raise SystemExit(main())

"""D2.3: LocalAPIServer seven cases.

验收: .venv/bin/python -m pytest tests/test_api_server.py -q
七例: /health 200; 空标题 400; progress=101 400; 只绑 loopback;
端口占用退 2(实现断言 OSError); 超大 body 413; 异常后仍可服务。
"""

from __future__ import annotations

import json
import threading
import urllib.error
import urllib.request
from typing import Any

import pytest

from desop.services import LocalAPIServer


def _make_server(port: int):
    events: list[dict[str, Any]] = []
    dismissed = threading.Event()
    expanded_flag = [False]

    def on_event(event):
        events.append({"kind": event.kind, "title": event.title})

    def on_dismiss():
        dismissed.set()

    def on_expand(val):
        expanded_flag[0] = val

    server = LocalAPIServer("127.0.0.1", port, on_event, on_dismiss, on_expand)
    server.start()
    return server, events, dismissed, expanded_flag


def _post(port: int, payload: bytes):
    req = urllib.request.Request(
        f"http://127.0.0.1:{port}/event",
        data=payload,
        headers={"Content-Type": "application/json"},
    )
    return urllib.request.urlopen(req, timeout=2.0)


class TestLocalAPIServer:
    def test_health_returns_200(self):
        server, *_ = _make_server(18101)
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:18101/health", timeout=2.0) as resp:
                assert resp.status == 200
                assert json.loads(resp.read())["ok"] is True
        finally:
            server.stop()

    def test_empty_title_returns_400(self):
        server, *_ = _make_server(18102)
        try:
            payload = json.dumps({"kind": "media", "title": "", "progress": 50}).encode()
            with pytest.raises(urllib.error.HTTPError) as exc:
                _post(18102, payload)
            assert exc.value.code == 400
        finally:
            server.stop()

    def test_progress_101_returns_400(self):
        server, *_ = _make_server(18103)
        try:
            payload = json.dumps({"kind": "media", "title": "Test", "progress": 101}).encode()
            with pytest.raises(urllib.error.HTTPError) as exc:
                _post(18103, payload)
            assert exc.value.code == 400
        finally:
            server.stop()

    def test_binds_only_loopback(self):
        server, *_ = _make_server(18104)
        try:
            host, _port = server.address
            assert host == "127.0.0.1"
        finally:
            server.stop()

    def test_port_occupied_returns_error(self):
        s1, *_ = _make_server(18105)
        try:
            with pytest.raises(OSError):
                LocalAPIServer("127.0.0.1", 18105, lambda e: None, lambda: None, lambda v: None)
        finally:
            s1.stop()

    def test_large_body_returns_413(self):
        server, *_ = _make_server(18106)
        try:
            with pytest.raises(urllib.error.HTTPError) as exc:
                _post(18106, b"x" * 20000)
            assert exc.value.code == 413
        finally:
            server.stop()

    def test_server_still_serves_after_error(self):
        server, events, _, _ = _make_server(18107)
        try:
            with pytest.raises(urllib.error.HTTPError):
                _post(18107, json.dumps({"kind": "media", "title": "", "progress": 50}).encode())

            with urllib.request.urlopen(f"http://127.0.0.1:18107/health", timeout=2.0) as resp:
                assert resp.status == 200

            with _post(18107, json.dumps({"kind": "media", "title": "OK", "progress": 50}).encode()) as resp:
                assert resp.status == 202
            assert len(events) == 1 and events[0]["title"] == "OK"
        finally:
            server.stop()

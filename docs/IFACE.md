# 接口冻结表（docs/IFACE.md）

按手册 17.3「跨文件卡须先冻结接口」。本文件记录跨文件改动涉及的签名，签名变更须先在此登记。

## CLI 子命令接口（D2.4）

来源：`desop/cli.py`

```python
def build_parser() -> argparse.ArgumentParser: ...
def main(argv: list[str] | None = None) -> int: ...
def run_commands(args: argparse.Namespace) -> int: ...
```

`start` / `run` 子命令接受可选 `--config PATH`（与 `status`/`stop`/`doctor` 一致）。
`main()` 对 start/run 使用 `args.config` 传入 `config_module.load()`。

## PersistenceService（D2.2）

来源：`desop/services.py`

```python
class PersistenceService:
    def __init__(self, config_path: Path) -> None: ...
    def save_atomic(self, data: dict[str, Any]) -> Path: ...
```

## LocalAPIServer（D2.3）

来源：`desop/services.py`

```python
class LocalAPIServer:
    def __init__(self, host: str, port: int, on_event, on_dismiss, on_expand) -> None: ...
    @property
    def address(self) -> tuple[str, int]: ...
    def start(self) -> None: ...
    def stop(self) -> None: ...
```

## ApplicationResolver（D2.6）

来源：`desop/services.py`

```python
class ApplicationResolver:
    def locate(self, name: str) -> str | None: ...
    def locate_structured(self, name: str) -> dict[str, object] | None: ...
```

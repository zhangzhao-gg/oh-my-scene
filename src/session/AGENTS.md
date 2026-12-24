# oh-my-scene/src/session/
> L2 | 父级 [场景内核](../AGENTS.md)

- `mod.rs` OH_MY_SCENE_HOME 可隔离工作目录，一个可见窗口持有一份用户缓存，文件共享锁标记存活，前台切换只更新时间，current 只读仍存活的窗口。

2026-12-24 使用本机文件锁区分活跃窗口与异常退出残留，不访问网络或改动 MOD。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md

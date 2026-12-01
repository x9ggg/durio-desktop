//! 写入归属的排队规则。每次只轮询一次（`now_or_never`），不依赖计时：释放之后的下一次轮询必定得到结论。

use std::pin::Pin;

use futures_util::FutureExt;

use super::*;

type Pending = Pin<Box<dyn Future<Output = WriteLease> + Send>>;

fn scope(root: &str) -> WriteScope {
    WriteScope::new(root, None)
}

fn ask(writes: &Arc<WriteCoordinator>, scope: WriteScope) -> Pending {
    let writes = writes.clone();
    Box::pin(async move { writes.acquire(scope).await })
}

/// 轮询一次：已取得时返回租约。
fn poll(pending: &mut Pending) -> Option<WriteLease> {
    pending.now_or_never()
}

#[test]
fn a_second_writer_in_the_same_workspace_waits_until_the_first_releases() {
    let writes = WriteCoordinator::new();
    let first = poll(&mut ask(&writes, scope("/w/app"))).expect("nobody holds /w/app");

    let mut second = ask(&writes, scope("/w/app"));
    assert!(
        poll(&mut second).is_none(),
        "the first writer still holds it"
    );
    assert!(poll(&mut second).is_none(), "asking again changes nothing");

    drop(first);
    assert!(poll(&mut second).is_some(), "released to the one waiting");
}

#[test]
fn nested_workspaces_and_one_directory_registered_twice_share_one_write_ownership() {
    let writes = WriteCoordinator::new();
    let same = DirectoryIdentity {
        volume: [7; 16],
        object: 42,
    };

    let parent = poll(&mut ask(&writes, scope("/w/app"))).unwrap();
    let mut child = ask(&writes, scope("/w/app/packages/web"));
    assert!(
        poll(&mut child).is_none(),
        "the child lies inside the parent"
    );
    drop(parent);
    let child = poll(&mut child).unwrap();
    let mut parent = ask(&writes, scope("/w/app"));
    assert!(poll(&mut parent).is_none(), "the parent contains the child");
    drop(child);
    drop(poll(&mut parent).unwrap());

    let alias = poll(&mut ask(&writes, WriteScope::new("/w/one", Some(same)))).unwrap();
    let mut other_path = ask(&writes, WriteScope::new("/x/other-path", Some(same)));
    assert!(
        poll(&mut other_path).is_none(),
        "the same directory under another path"
    );
    drop(alias);
    assert!(poll(&mut other_path).is_some());
}

#[test]
fn separate_directories_are_written_at_the_same_time() {
    let writes = WriteCoordinator::new();
    let identity = |object| {
        Some(DirectoryIdentity {
            volume: [1; 16],
            object,
        })
    };

    let _app = poll(&mut ask(&writes, WriteScope::new("/w/app", identity(1)))).unwrap();
    let sibling = poll(&mut ask(&writes, WriteScope::new("/w/app2", identity(2))));
    let unknown = poll(&mut ask(&writes, WriteScope::new("/w/old", None)));
    let also_unknown = poll(&mut ask(&writes, WriteScope::new("/w/older", None)));

    assert!(sibling.is_some(), "/w/app2 is not inside /w/app");
    assert!(
        unknown.is_some() && also_unknown.is_some(),
        "no identity is not a shared identity"
    );
}

#[test]
fn waiters_are_served_in_order_nobody_overtakes_an_overlapping_waiter_and_one_who_gives_up_leaves()
{
    let writes = WriteCoordinator::new();
    let holder = poll(&mut ask(&writes, scope("/w/app"))).unwrap();
    let mut earlier = ask(&writes, scope("/w/app"));
    assert!(poll(&mut earlier).is_none());
    let unrelated = poll(&mut ask(&writes, scope("/w/elsewhere")));
    let blocker = poll(&mut ask(&writes, scope("/w/app/src")));

    assert!(unrelated.is_some(), "an unrelated directory is not held up");
    assert!(
        blocker.is_none(),
        "/w/app/src does not overtake the earlier waiter for /w/app"
    );
    // 没取得就放弃的申请（上面的 blocker）退出队列，不释放别人的归属，也不再挡住后来者。
    assert!(
        poll(&mut earlier).is_none(),
        "the holder still holds /w/app"
    );

    let mut later = ask(&writes, scope("/w/app/src"));
    assert!(poll(&mut later).is_none());
    drop(holder);
    assert!(poll(&mut later).is_none(), "the earlier waiter goes first");
    let earlier = poll(&mut earlier).expect("first in line");
    drop(earlier);
    assert!(poll(&mut later).is_some());
}

/// 票 72：申请在提出时就排进队列，不等第一次轮询：重开后为遗留写入者先提出的申请，排在之后才轮询到的申请前面。
#[test]
fn an_ask_takes_its_place_in_the_queue_when_made_not_when_first_polled() {
    let writes = WriteCoordinator::new();
    let mut earlier = Box::pin(writes.acquire(scope("/w")));

    let mut later = ask(&writes, scope("/w"));
    assert!(
        poll(&mut later).is_none(),
        "the earlier ask is ahead although never polled"
    );
    let held = earlier
        .as_mut()
        .now_or_never()
        .expect("the earlier ask is first");
    drop(held);
    assert!(poll(&mut later).is_some());
}

/// 票 157 / Defect #2：多范围 `publish_all_async` 必须全有或全无原子准入，并在丢弃时一次性唤醒等待中的扫描。
#[test]
fn publish_all_async_admits_all_scopes_atomically_without_partial_publication() {
    let writes = WriteCoordinator::new();
    let parent = scope("/proj");
    let child = scope("/proj/sub");
    let sibling = scope("/other");

    // 1. `/proj/sub` 正在进行基线扫描时，申请 `[parent, child, sibling]` 必须等待且绝不先登记 `sibling` 或 `parent`。
    let cap_child = Box::pin(writes.protect_baseline(&child))
        .now_or_never()
        .expect("no publication active");
    let mut pub_all =
        Box::pin(writes.publish_all_async(vec![parent.clone(), child.clone(), sibling.clone()]));
    assert!(
        pub_all.as_mut().now_or_never().is_none(),
        "publish_all_async must wait while any scope overlaps an active Capture"
    );

    // 关键：等待期间 `sibling` 未被半途写入 `publishing`，因此 `/other` 的基线扫描立即可进入且不死锁。
    let cap_sibling = Box::pin(writes.protect_baseline(&sibling))
        .now_or_never()
        .expect("partial publication must not be registered while publish_all_async waits");
    drop(cap_sibling);

    // 2. 释放 `/proj/sub` 扫描后，全部范围在单次锁内一并准入；随后对 `parent` 与 `sibling` 的扫描均须等待。
    drop(cap_child);
    let pub_leases = pub_all
        .as_mut()
        .now_or_never()
        .expect("all scopes admitted atomically once blocking Capture drops");

    let mut cap_parent = Box::pin(writes.protect_baseline(&parent));
    let mut cap_other = Box::pin(writes.protect_baseline(&sibling));
    assert!(cap_parent.as_mut().now_or_never().is_none());
    assert!(cap_other.as_mut().now_or_never().is_none());

    // 3. 丢弃单一多范围守卫后，所有等待中的扫描均被唤醒。
    drop(pub_leases);
    assert!(cap_parent.as_mut().now_or_never().is_some());
    assert!(cap_other.as_mut().now_or_never().is_some());
}

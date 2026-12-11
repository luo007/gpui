use super::Callbacks;
use std::{cell::RefCell, rc::Rc};

#[test]
fn 活跃窗口继续接收进入和离开通知() {
    let callbacks = Callbacks::default();
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    callbacks
        .hovered_status_change
        .set(Some(Box::new(move |hovered| {
            recorded.borrow_mut().push(hovered)
        })));

    callbacks.notify_hovered(true);
    callbacks.notify_hovered(false);

    assert_eq!(*events.borrow(), vec![true, false]);
    assert!(callbacks.hovered_status_change.take().is_some());
}

#[test]
fn 窗口移除前同时撤销三种状态回调() {
    let callbacks = Callbacks::default();
    callbacks
        .active_status_change
        .set(Some(Box::new(|_| panic!("关闭后不得触发激活回调"))));
    callbacks
        .visibility_change
        .set(Some(Box::new(|_| panic!("关闭后不得触发可见性回调"))));
    callbacks
        .hovered_status_change
        .set(Some(Box::new(|_| panic!("关闭后不得触发悬停回调"))));

    callbacks.retire();
    callbacks.notify_hovered(false);

    assert!(callbacks.closed.get());
    assert!(callbacks.active_status_change.take().is_none());
    assert!(callbacks.visibility_change.take().is_none());
    assert!(callbacks.hovered_status_change.take().is_none());
}

#[test]
fn 悬停回调期间关闭不重新登记旧窗口回调() {
    let callbacks = Rc::new(Callbacks::default());
    let owner = Rc::downgrade(&callbacks);
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    callbacks
        .hovered_status_change
        .set(Some(Box::new(move |hovered| {
            recorded.borrow_mut().push(hovered);
            owner.upgrade().expect("测试窗口回调仍存在").retire();
        })));

    callbacks.notify_hovered(true);
    callbacks.notify_hovered(false);

    assert_eq!(*events.borrow(), vec![true]);
    assert!(callbacks.hovered_status_change.take().is_none());
}

#[test]
fn 激活回调期间关闭不重新登记且忽略排队通知() {
    let callbacks = Rc::new(Callbacks::default());
    let owner = Rc::downgrade(&callbacks);
    callbacks.active_status_change.set(Some(Box::new(move |_| {
        owner.upgrade().expect("回调存在").retire();
    })));
    callbacks.notify_active(true);
    callbacks.notify_active(false);
    assert!(callbacks.closed.get());
    assert!(callbacks.active_status_change.take().is_none());
}

#[test]
fn 可见性回调期间关闭不重新登记且忽略排队通知() {
    let callbacks = Rc::new(Callbacks::default());
    let owner = Rc::downgrade(&callbacks);
    callbacks.visibility_change.set(Some(Box::new(move |_| {
        owner.upgrade().expect("回调存在").retire();
    })));
    callbacks.notify_visibility(gpui::WindowVisibility::Hidden);
    callbacks.notify_visibility(gpui::WindowVisibility::Hidden);
    assert!(callbacks.closed.get());
    assert!(callbacks.visibility_change.take().is_none());
}

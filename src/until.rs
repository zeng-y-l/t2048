use pin_project_lite::pin_project;
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

pub trait Moment: Future<Output = ()> {}

pin_project!(
    /// 包装一个不返回的future，在ready后再`.await`将立刻返回
    #[derive(Debug)]
    #[must_use = "futures do nothing unless you `.await` or poll them"]
    pub struct Until<F> {
        #[pin]
        inner: UntilEnum<F>,
    }
);

impl<F> Until<F> {
    pub fn new(inner: F) -> Self {
        Self {
            inner: UntilEnum::Pending { inner },
        }
    }
}

impl<F: Future<Output = ()>> Future for Until<F> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.project().inner.poll(cx)
    }
}

impl<F: Future<Output = ()>> Moment for Until<F> {}

pin_project!(
    #[derive(Debug)]
    #[must_use = "futures do nothing unless you `.await` or poll them"]
    #[project = UntilProj]
    enum UntilEnum<F> {
        Pending {
            #[pin]
            inner: F,
        },
        Ready,
    }
);

impl<F: Future<Output = ()>> Future for UntilEnum<F> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        match self.as_mut().project() {
            UntilProj::Ready => Poll::Ready(()),
            UntilProj::Pending { inner } => {
                let poll = inner.poll(cx);
                if let Poll::Ready(()) = poll {
                    self.set(UntilEnum::Ready);
                }
                poll
            }
        }
    }
}

#[cfg(test)]
mod test {
    use crate::until::Until;
    use smol::pin;
    use std::cell::Cell;

    #[test]
    fn test() {
        smol::block_on(async {
            let x = Cell::new(0);

            let fut = Until::new(async {
                x.set(x.get() + 1);
            });
            pin!(fut);

            assert_eq!(x.get(), 0);
            (&mut fut).await;
            assert_eq!(x.get(), 1);
            (&mut fut).await;
            assert_eq!(x.get(), 1);
        });
    }
}

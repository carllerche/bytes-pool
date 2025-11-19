use bytes::BufMut;
use bytes_pool::Pool;

#[test]
fn test_create_pool() {
    let pool = Pool::new(1024, 10);
    assert_eq!(pool.buffer_size(), 1024);
    assert_eq!(pool.buffer_count(), 10);
    assert_eq!(pool.available(), 10);
}

#[test]
fn test_alloc_and_return() {
    let pool = Pool::new(1024, 2);
    assert_eq!(pool.available(), 2);

    let buf1 = pool.alloc().unwrap();
    assert_eq!(pool.available(), 1);
    assert_eq!(buf1.capacity(), 1024);
    assert_eq!(buf1.len(), 0);

    let buf2 = pool.alloc().unwrap();
    assert_eq!(pool.available(), 0);

    // Pool should be exhausted
    assert!(pool.alloc().is_err());

    // Return one buffer
    drop(buf1);
    assert_eq!(pool.available(), 1);

    // Can allocate again
    let _buf3 = pool.alloc().unwrap();
    assert_eq!(pool.available(), 0);

    drop(buf2);
    assert_eq!(pool.available(), 1);
}

#[test]
fn test_write_to_buffer() {
    let pool = Pool::new(1024, 1);
    let mut buf = pool.alloc().unwrap();

    buf.put_slice(b"hello world");
    assert_eq!(&buf[..], b"hello world");
    assert_eq!(buf.len(), 11);
}

#[test]
fn test_clone_pool() {
    let pool1 = Pool::new(1024, 2);
    let pool2 = pool1.clone();

    let _buf = pool1.alloc().unwrap();
    assert_eq!(pool1.available(), 1);
    assert_eq!(pool2.available(), 1); // Same underlying pool
}

#[test]
fn test_clear_buffer() {
    let pool = Pool::new(1024, 1);
    let mut buf = pool.alloc().unwrap();

    buf.put_slice(b"test data");
    assert_eq!(buf.len(), 9);

    buf.clear();
    assert_eq!(buf.len(), 0);
    assert!(buf.is_empty());
}

#[test]
fn test_multiple_writes() {
    let pool = Pool::new(1024, 1);
    let mut buf = pool.alloc().unwrap();

    buf.put_slice(b"hello");
    buf.put_slice(b" ");
    buf.put_slice(b"world");

    assert_eq!(&buf[..], b"hello world");
}

#[test]
fn test_buf_mut_remaining() {
    let pool = Pool::new(1024, 1);
    let mut buf = pool.alloc().unwrap();

    assert_eq!(buf.remaining_mut(), 1024);

    buf.put_slice(b"test");
    assert_eq!(buf.remaining_mut(), 1020);
}

#[test]
#[should_panic(expected = "buffer_size must be greater than zero")]
fn test_zero_buffer_size() {
    Pool::new(0, 10);
}

#[test]
#[should_panic(expected = "buffer_count must be greater than zero")]
fn test_zero_buffer_count() {
    Pool::new(1024, 0);
}

#[test]
#[should_panic(expected = "buffer_size must be a power of 2")]
fn test_non_power_of_two() {
    Pool::new(1000, 10);
}

#[test]
fn test_pool_dropped_before_buffer() {
    let buf = {
        let pool = Pool::new(1024, 1);
        pool.alloc().unwrap()
    };
    // Pool is dropped but buffer still valid due to Arc
    assert_eq!(buf.capacity(), 1024);
    // Buffer drop should work fine
    drop(buf);
}

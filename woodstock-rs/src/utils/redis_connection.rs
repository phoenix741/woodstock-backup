//! Redis connections without timeouts, as with redis 0.32.
//!
//! redis 1.x gives up on a reply after 500 ms and on a connection attempt after
//! 1 s. The first breaks blocking reads (`XREAD BLOCK`); both would make a busy
//! server drop distributed locks. Open command connections here. Pub/sub
//! connections have no reply to wait for and are opened directly.

use redis::{
    aio::{ConnectionManager, ConnectionManagerConfig, MultiplexedConnection},
    AsyncConnectionConfig, Client, RedisResult,
};

/// Opens a multiplexed connection.
///
/// # Errors
/// Fails if the server cannot be reached.
pub async fn multiplexed(client: &Client) -> RedisResult<MultiplexedConnection> {
    let config = AsyncConnectionConfig::new()
        .set_response_timeout(None)
        .set_connection_timeout(None);
    client
        .get_multiplexed_async_connection_with_config(&config)
        .await
}

/// Opens a connection that reconnects by itself.
///
/// # Errors
/// Fails if the server cannot be reached.
pub async fn connection_manager(client: Client) -> RedisResult<ConnectionManager> {
    let config = ConnectionManagerConfig::new()
        .set_response_timeout(None)
        .set_connection_timeout(None);
    ConnectionManager::new_with_config(client, config).await
}

#[cfg(test)]
mod tests {
    use redis::streams::{StreamReadOptions, StreamReadReply};
    use redis::AsyncCommands;

    use super::*;

    fn client() -> Client {
        let host = std::env::var("REDIS_HOST").unwrap_or_else(|_| "localhost".into());
        Client::open(format!("redis://{host}/")).unwrap()
    }

    async fn blocking_read<C: redis::aio::ConnectionLike + Send + Sync>(
        mut conn: C,
    ) -> RedisResult<Option<StreamReadReply>> {
        let options = StreamReadOptions::default().block(1_500);
        conn.xread_options(&["test:redis_connection:empty"], &["$"], &options)
            .await
    }

    #[tokio::test]
    async fn a_blocking_read_waits_for_as_long_as_it_asks() {
        let reply = blocking_read(multiplexed(&client()).await.unwrap()).await;
        assert!(matches!(reply, Ok(None)), "{reply:?}");

        let reply = blocking_read(connection_manager(client()).await.unwrap()).await;
        assert!(matches!(reply, Ok(None)), "{reply:?}");
    }
}

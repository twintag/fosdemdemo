use anyhow::Result;
use arrow_flight::sql::client::FlightSqlServiceClient;
use futures::TryStreamExt;
use std::env;
use tonic::transport::{Channel, Endpoint};

/// Creates a new FlightSqlServiceClient for the passed endpoint
async fn new_client(dsn: String) -> Result<FlightSqlServiceClient<Channel>> {
    let endpoint = Endpoint::new(dsn)?;
    let channel = endpoint.connect().await?;
    Ok(FlightSqlServiceClient::new(channel))
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::init();

    // Get the server address from environment or use default
    let server_addr =
        env::var("FLIGHT_SQL_ADDR").unwrap_or_else(|_| "http://localhost:50051".to_string());

    println!("Connecting to Flight SQL server at: {}", server_addr);

    // Create client
    let mut client = new_client(server_addr).await?;

    println!("\n=== Example 1: Query users table ===");
    let query = "SELECT * from users LIMIT 5";
    println!("Executing: {}", query);

    let mut stmt = client.prepare(query.to_string(), None).await?;
    let flight_info = stmt.execute().await?;

    // Fetch results
    for endpoint in flight_info.endpoint {
        if let Some(ticket) = &endpoint.ticket {
            let mut stream = client.do_get(ticket.clone()).await?;

            while let Some(batch) = stream.try_next().await? {
                println!("Received batch with {} rows", batch.num_rows());
                println!("{:?}", batch);
            }
        }
    }

    Ok(())
}

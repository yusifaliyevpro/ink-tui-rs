//! Port of Ink's `examples/incremental-rendering`.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ink_tui::prelude::*;

const SERVICES: [&str; 30] = [
    "Server Authentication Module - Handles JWT token validation, OAuth2 flows, and session management across distributed systems",
    "Database Connection Pool - Maintains persistent connections to PostgreSQL cluster with automatic failover and load balancing",
    "API Gateway Service - Routes incoming HTTP requests to microservices with rate limiting and request transformation",
    "User Profile Manager - Caches user data in Redis with write-through policy and invalidation strategies",
    "Payment Processing Engine - Integrates with Stripe, PayPal, and Square APIs for transaction processing",
    "Email Notification Queue - Processes outbound emails through SendGrid with retry logic and delivery tracking",
    "File Storage Handler - Manages S3 bucket operations with multipart uploads and CDN integration",
    "Search Indexer Service - Maintains Elasticsearch indices with real-time document updates and reindexing",
    "Metrics Aggregation Pipeline - Collects and processes telemetry data for Prometheus and Grafana dashboards",
    "WebSocket Connection Manager - Handles real-time bidirectional communication for chat and notifications",
    "Cache Invalidation Service - Coordinates distributed cache updates across Redis cluster nodes",
    "Background Job Processor - Executes async tasks via RabbitMQ with dead letter queue handling",
    "Session Store Manager - Persists user sessions in DynamoDB with TTL and cross-region replication",
    "Rate Limiter Module - Enforces API quotas using token bucket algorithm with Redis backend",
    "Content Delivery Network - Serves static assets through Cloudflare with edge caching and GZIP compression",
    "Logging Aggregator - Streams application logs to ELK stack with structured JSON formatting",
    "Health Check Monitor - Performs periodic service health checks with circuit breaker pattern implementation",
    "Configuration Manager - Loads environment-specific settings from Consul with hot reload capability",
    "Security Scanner Service - Runs automated vulnerability scans and dependency checks on deployed applications",
    "Backup Orchestrator - Schedules and executes automated database backups with encryption and versioning",
    "Load Balancer Controller - Manages NGINX upstream servers with health-based traffic distribution",
    "Container Orchestration - Coordinates Docker container lifecycle via Kubernetes with auto-scaling policies",
    "Message Bus Coordinator - Routes events through Apache Kafka topics with guaranteed delivery semantics",
    "Analytics Data Warehouse - Aggregates business metrics in Snowflake with incremental ETL processes",
    "API Documentation Service - Generates and serves OpenAPI specs with interactive Swagger UI",
    "Feature Flag Manager - Controls feature rollouts using LaunchDarkly with user targeting and percentage rollouts",
    "Audit Trail Logger - Records all user actions and system events for compliance and security analysis",
    "Image Processing Pipeline - Resizes and optimizes uploaded images using Sharp with multiple format outputs",
    "Geolocation Service - Resolves IP addresses to geographic coordinates using MaxMind GeoIP2 database",
    "Recommendation Engine - Generates personalized content suggestions using collaborative filtering algorithms",
];

const ACTIONS: [&str; 6] = ["PROCESSING", "COMPLETED", "UPDATING", "SYNCING", "VALIDATING", "EXECUTING"];

/// The time of day in UTC.
fn current_time() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("{:02}:{:02}:{:02}", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60)
}

fn generate_log_line(index: usize, value: u32) -> String {
    format!(
        "[{}] Worker-{index} {}: Batch={value} Throughput={:.0}req/s Memory={:.1}MB CPU={:.1}%",
        current_time(),
        fastrand::choice(ACTIONS).unwrap_or_default(),
        fastrand::f64() * 1000.0,
        fastrand::f64() * 512.0,
        fastrand::f64() * 100.0,
    )
}

fn progress_bar(value: usize) -> String {
    let filled = value / 5;
    "█".repeat(filled) + &"░".repeat(20 - filled)
}

#[component]
fn Progress(number: usize, value: usize, color: Color) -> Element {
    jsx! { <Text>"Progress " {number} ": " <Text color={color}>{progress_bar(value)}</Text> " " {value} "%"</Text> }
}

#[component]
pub fn IncrementalRendering() -> Element {
    let app = use_app();
    let terminal_height = use_window_size().rows;

    // Everything except the logs and services takes about 15 lines.
    let available_lines = terminal_height.saturating_sub(15).max(10);

    // About 30% for logs and 70% for services.
    let log_line_count = (available_lines * 3 / 10).max(3);
    let service_count = (available_lines * 7 / 10).clamp(5, SERVICES.len());

    let (selected_index, set_selected_index) = use_state(|| 0);
    let (timestamp, set_timestamp) = use_state(current_time);
    let (counter, set_counter) = use_state(|| 0);
    let (fps, set_fps) = use_state(|| 0);
    let (progress, set_progress) = use_state(|| [0; 3]);
    let (random_value, set_random_value) = use_state(|| 0);
    let (log_lines, set_log_lines) =
        use_state(|| (0..log_line_count).map(|index| generate_log_line(index, 0)).collect::<Vec<_>>());

    if selected_index >= service_count {
        set_selected_index.set(service_count - 1);
    }

    if log_lines.len() != log_line_count {
        let mut lines = log_lines.clone();
        lines.truncate(log_line_count);
        lines.extend((lines.len()..log_line_count).map(|index| generate_log_line(index, 0)));
        set_log_lines.set(lines);
    }

    // Update the time and counter every second.
    use_effect(
        move || {
            let update = move || {
                set_timestamp.set(current_time());
                set_counter.update(|counter| counter + 1);
            };
            let timer = set_interval(update, Duration::from_secs(1));
            move || timer.clear()
        },
        (),
    );

    // Update a lot, about 60 times per second.
    use_effect(
        move || {
            let mut frame_count = 0;
            let mut last_time = Instant::now();
            let update = move || {
                set_progress.update(|[a, b, c]| [(a + 1) % 101, (b + 2) % 101, (c + 3) % 101]);
                set_random_value.set(fastrand::u32(0..1000));

                // Only one line changes each frame, like in real logs.
                let (random, value) = (fastrand::usize(..), fastrand::u32(0..1000));
                set_log_lines.update(move |mut lines| {
                    let index = random % lines.len();
                    lines[index] = generate_log_line(index, value);
                    lines
                });

                frame_count += 1;
                if last_time.elapsed() >= Duration::from_secs(1) {
                    set_fps.set(frame_count);
                    frame_count = 0;
                    last_time = Instant::now();
                }
            };
            let timer = set_interval(update, Duration::from_millis(16));
            move || timer.clear()
        },
        (),
    );

    use_input(move |input, key| {
        if key.up_arrow {
            set_selected_index.update(move |index| (index + service_count - 1) % service_count);
        }

        if key.down_arrow {
            set_selected_index.update(move |index| (index + 1) % service_count);
        }

        if input == "q" {
            app.exit();
        }
    });

    jsx! {
        <Box flexDirection="column" height="100%">
            <Box borderStyle="round" borderColor="cyan" paddingX={2} paddingY={1}>
                <Box flexDirection="column">
                    <Text bold color="cyan">"Incremental Rendering Demo - incrementalRendering=true"</Text>
                    <Text dimColor>"Use ↑/↓ arrows to navigate • Press q to quit • FPS: " {fps}</Text>
                    <Text>
                        "Time: " <Text color="green">{timestamp}</Text>
                        " • Updates: " <Text color="yellow">{counter}</Text>
                        " • Random: " <Text color="cyan">{random_value}</Text>
                    </Text>
                    <Progress number={1} value={progress[0]} color={Color::Green} />
                    <Progress number={2} value={progress[1]} color={Color::Yellow} />
                    <Progress number={3} value={progress[2]} color={Color::Red} />
                </Box>
            </Box>

            <Box borderStyle="single" borderColor="yellow" paddingX={2} paddingY={1} marginTop={1}>
                <Box flexDirection="column">
                    <Text bold color="yellow">"Live Logs (only 1-2 lines update per frame):"</Text>
                    for line in &log_lines {
                        <Text key={line} color="green">{line}</Text>
                    }
                </Box>
            </Box>

            <Box
                borderStyle="single"
                borderColor="gray"
                paddingX={2}
                paddingY={1}
                marginTop={1}
                flexGrow={1}
                flexDirection="column"
            >
                <Text bold color="magenta">
                    "System Services Monitor (" {service_count} " of " {SERVICES.len()} " services):"
                </Text>
                for (index, service) in SERVICES[..service_count].iter().enumerate() {
                    <Text key={service} color={if index == selected_index { "blue" } else { "white" }}>
                        {if index == selected_index { "> " } else { "  " }}
                        {service}
                    </Text>
                }
            </Box>

            <Box borderStyle="round" borderColor="magenta" paddingX={2} marginTop={1}>
                <Text>"Selected: " <Text bold color="magenta">{SERVICES.get(selected_index)}</Text></Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    let options = RenderOptions { incremental_rendering: true, ..RenderOptions::default() };
    render_with(jsx! { <IncrementalRendering /> }, options).wait_until_exit()
}

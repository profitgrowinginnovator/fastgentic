//! Each feature is built separately. Type checks exercise compilation and
//! linkage only. No service, protocol or business outcome is simulated here.
fn main() {
    #[cfg(feature = "rust_decimal")]
    {
        use rust_decimal::Decimal;
        assert_eq!(
            Decimal::new(125, 2).checked_mul(Decimal::new(2, 0)),
            Some(Decimal::new(250, 2))
        );
    }
    #[cfg(feature = "cel")]
    {
        let p = cel::Program::compile("3 * 4 == 12").unwrap();
        assert_eq!(
            p.execute(&cel::Context::default()).unwrap(),
            cel::Value::Bool(true)
        );
    }
    #[cfg(feature = "cedar-policy")]
    {
        let policy = "permit(principal, action, resource);"
            .parse::<cedar_policy::PolicySet>()
            .unwrap();
        assert_eq!(policy.policies().count(), 1);
    }
    #[cfg(feature = "cloudevents-sdk")]
    {
        use cloudevents::{EventBuilder, EventBuilderV10};
        EventBuilderV10::new()
            .id("1")
            .source("urn:probe")
            .ty("sample")
            .build()
            .unwrap();
    }
    #[cfg(feature = "pgvector")]
    assert_eq!(pgvector::Vector::from(vec![1., 2.]).to_vec(), vec![1., 2.]);
    #[cfg(feature = "tracing")]
    tracing::info!(test = true, "bounded probe");
    #[cfg(feature = "tracing-subscriber")]
    drop(tracing_subscriber::registry());
    #[cfg(feature = "opentelemetry")]
    drop(opentelemetry::Context::new());
    #[cfg(feature = "opentelemetry_sdk")]
    drop(opentelemetry_sdk::trace::SdkTracerProvider::builder().build());
    #[cfg(feature = "opentelemetry-otlp")]
    drop(opentelemetry_otlp::SpanExporter::builder());
    #[cfg(feature = "rig-core")]
    drop(rig_core::completion::Message::user("probe"));
    #[cfg(feature = "rig-agent")]
    println!("{}", std::mem::size_of::<rig_agent::run::AgentRunStep>());
    #[cfg(feature = "rig-evals")]
    println!("{}", std::mem::size_of::<rig_evals::Score>());
    #[cfg(feature = "rig-otel")]
    println!("{}", std::mem::size_of::<rig_otel::GenAiSemconv>());
    #[cfg(feature = "rmcp")]
    println!("{}", std::mem::size_of::<rmcp::model::InitializeResult>());
    #[cfg(feature = "a2a-lf")]
    println!("{}", std::mem::size_of::<a2a::agent_card::AgentCard>());
    #[cfg(feature = "async-nats")]
    println!("{}", std::mem::size_of::<async_nats::jetstream::Context>());
    #[cfg(feature = "audit-trail")]
    println!("{}", std::mem::size_of::<audit_trail::Timestamp>());
    #[cfg(feature = "docling-core")]
    println!("{}", std::mem::size_of::<docling_core::DoclingDocument>());
    #[cfg(feature = "tracing-appender")]
    println!(
        "{}",
        std::mem::size_of::<tracing_appender::non_blocking::NonBlocking>()
    );
    #[cfg(feature = "tracing-opentelemetry")]
    println!(
        "{}",
        std::mem::size_of::<tracing_opentelemetry::SetParentError>()
    );
    println!("probe passed");
}

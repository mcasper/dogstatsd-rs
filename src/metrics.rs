use std::fmt::Write;
use std::time::{Duration, SystemTime};

pub(crate) fn format_for_send<M, I, S>(
    in_metric: &M,
    in_namespace: &str,
    tags: I,
    default_tags: &[u8],
) -> Vec<u8>
where
    M: Metric,
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let metric = in_metric.metric_type_format();
    let namespace = if in_metric.uses_namespace() {
        in_namespace
    } else {
        ""
    };
    let mut buf = Vec::with_capacity(metric.len() + namespace.len());

    if !namespace.is_empty() {
        buf.extend_from_slice(namespace.as_bytes());
        buf.extend_from_slice(b".");
    }

    buf.extend_from_slice(metric.as_bytes());

    let mut tags_iter = tags.into_iter();
    let mut next_tag = tags_iter.next();
    let has_tags = next_tag.is_some();

    if next_tag.is_some() || !default_tags.is_empty() {
        buf.extend_from_slice(b"|#");
    }

    while next_tag.is_some() {
        buf.extend_from_slice(next_tag.unwrap().as_ref().as_bytes());

        next_tag = tags_iter.next();

        if next_tag.is_some() {
            buf.extend_from_slice(b",");
        }
    }

    if !default_tags.is_empty() {
        if has_tags {
            buf.extend_from_slice(b",");
        }

        buf.extend_from_slice(default_tags);
    }

    buf
}

pub(crate) trait Metric {
    fn metric_type_format(&self) -> String;

    fn uses_namespace(&self) -> bool {
        true
    }
}

pub(crate) enum CountMetric<'a> {
    Incr(&'a str, i64),
    Decr(&'a str, i64),
    Arbitrary(&'a str, i64),
}

impl Metric for CountMetric<'_> {
    // my_count:1|c
    // my_count:-1|c
    fn metric_type_format(&self) -> String {
        match *self {
            CountMetric::Incr(stat, amount) => {
                let mut buf = String::with_capacity(3 + stat.len() + amount.to_string().len() + 3);
                buf.push_str(stat);
                let _ = write!(buf, ":{amount}|c");
                buf
            }
            CountMetric::Decr(stat, amount) => {
                let mut buf = String::with_capacity(3 + stat.len() + amount.to_string().len() + 4);
                buf.push_str(stat);
                // Widened so that negating `i64::MIN` can't overflow
                let _ = write!(buf, ":{}|c", -i128::from(amount));
                buf
            }
            CountMetric::Arbitrary(stat, amount) => {
                let mut buf = String::with_capacity(3 + stat.len() + 23);
                buf.push_str(stat);
                buf.push(':');
                buf.push_str(&amount.to_string());
                buf.push_str("|c");
                buf
            }
        }
    }
}

pub(crate) struct TimeMetric<'a> {
    elapsed_millis: i128,
    stat: &'a str,
}

impl Metric for TimeMetric<'_> {
    // my_stat:500|ms
    fn metric_type_format(&self) -> String {
        let mut buf = String::with_capacity(3 + self.stat.len() + 11);
        buf.push_str(self.stat);
        buf.push(':');
        buf.push_str(&self.elapsed_millis.to_string());
        buf.push_str("|ms");
        buf
    }
}

fn signed_millis(duration: Duration) -> i128 {
    i128::try_from(duration.as_millis()).unwrap_or(i128::MAX)
}

impl<'a> TimeMetric<'a> {
    pub(crate) fn from_system_times(
        stat: &'a str,
        start_time: SystemTime,
        end_time: SystemTime,
    ) -> Self {
        let elapsed_millis = match end_time.duration_since(start_time) {
            Ok(duration) => signed_millis(duration),
            Err(error) => -signed_millis(error.duration()),
        };
        TimeMetric {
            elapsed_millis,
            stat,
        }
    }
}

pub(crate) struct TimingMetric<'a> {
    ms: i64,
    stat: &'a str,
}

impl Metric for TimingMetric<'_> {
    // my_stat:500|ms
    fn metric_type_format(&self) -> String {
        let ms = self.ms.to_string();
        let mut buf = String::with_capacity(3 + self.stat.len() + ms.len());
        buf.push_str(self.stat);
        buf.push(':');
        buf.push_str(&ms);
        buf.push_str("|ms");
        buf
    }
}

impl<'a> TimingMetric<'a> {
    pub(crate) fn new(stat: &'a str, ms: i64) -> Self {
        TimingMetric { ms, stat }
    }
}

pub(crate) struct GaugeMetric<'a> {
    stat: &'a str,
    val: &'a str,
}

impl Metric for GaugeMetric<'_> {
    // my_gauge:1000|g
    fn metric_type_format(&self) -> String {
        let mut buf = String::with_capacity(3 + self.stat.len() + self.val.len());
        buf.push_str(self.stat);
        buf.push(':');
        buf.push_str(self.val);
        buf.push_str("|g");
        buf
    }
}

impl<'a> GaugeMetric<'a> {
    pub(crate) fn new(stat: &'a str, val: &'a str) -> Self {
        GaugeMetric { stat, val }
    }
}

pub(crate) struct HistogramMetric<'a> {
    stat: &'a str,
    val: &'a str,
}

impl Metric for HistogramMetric<'_> {
    // my_histogram:1000|h
    fn metric_type_format(&self) -> String {
        let mut buf = String::with_capacity(3 + self.stat.len() + self.val.len());
        buf.push_str(self.stat);
        buf.push(':');
        buf.push_str(self.val);
        buf.push_str("|h");
        buf
    }
}

impl<'a> HistogramMetric<'a> {
    pub(crate) fn new(stat: &'a str, val: &'a str) -> Self {
        HistogramMetric { stat, val }
    }
}

pub(crate) struct DistributionMetric<'a> {
    stat: &'a str,
    val: &'a str,
}

impl Metric for DistributionMetric<'_> {
    // my_distribution:1000|d
    fn metric_type_format(&self) -> String {
        let mut buf = String::with_capacity(3 + self.stat.len() + self.val.len());
        buf.push_str(self.stat);
        buf.push(':');
        buf.push_str(self.val);
        buf.push_str("|d");
        buf
    }
}

impl<'a> DistributionMetric<'a> {
    pub(crate) fn new(stat: &'a str, val: &'a str) -> Self {
        DistributionMetric { stat, val }
    }
}

pub(crate) struct SetMetric<'a> {
    stat: &'a str,
    val: &'a str,
}

impl Metric for SetMetric<'_> {
    // my_set:45|s
    fn metric_type_format(&self) -> String {
        let mut buf = String::with_capacity(3 + self.stat.len() + self.val.len());
        buf.push_str(self.stat);
        buf.push(':');
        buf.push_str(self.val);
        buf.push_str("|s");
        buf
    }
}

impl<'a> SetMetric<'a> {
    pub(crate) fn new(stat: &'a str, val: &'a str) -> Self {
        SetMetric { stat, val }
    }
}

/// Represents the different states a service can be in
#[derive(Clone, Copy, Debug)]
pub enum ServiceStatus {
    /// OK State
    OK,
    /// Warning State
    Warning,
    /// Critical State
    Critical,
    /// Unknown State
    Unknown,
}

impl ServiceStatus {
    fn to_int(self) -> i32 {
        match self {
            ServiceStatus::OK => 0,
            ServiceStatus::Warning => 1,
            ServiceStatus::Critical => 2,
            ServiceStatus::Unknown => 3,
        }
    }
}

/// Struct for adding optional pieces to a service check
#[derive(Default, Clone, Copy, Debug)]
pub struct ServiceCheckOptions<'a> {
    /// An optional timestamp to include with the check
    pub timestamp: Option<i32>,
    /// An optional hostname to include with the check
    pub hostname: Option<&'a str>,
    /// An optional message to include with the check
    pub message: Option<&'a str>,
}

impl ServiceCheckOptions<'_> {
    fn len(&self) -> usize {
        let mut length = 0;
        length += self.timestamp.map_or(0, |ts| format!("{ts}").len() + 3);
        length += self.hostname.map_or(0, |host| host.len() + 3);
        length += self.message.map_or(0, |msg| msg.len() + 3);
        length
    }
}

pub(crate) struct ServiceCheck<'a> {
    stat: &'a str,
    val: ServiceStatus,
    options: ServiceCheckOptions<'a>,
}

impl Metric for ServiceCheck<'_> {
    fn uses_namespace(&self) -> bool {
        false
    }

    // _sc|my_service.can_connect|1
    fn metric_type_format(&self) -> String {
        let mut buf = String::with_capacity(6 + self.stat.len() + self.options.len());
        buf.push_str("_sc|");
        buf.push_str(self.stat);
        buf.push('|');
        let _ = write!(buf, "{}", self.val.to_int());

        if let Some(timestamp) = self.options.timestamp {
            buf.push_str("|d:");
            let _ = write!(buf, "{timestamp}");
        }

        if let Some(hostname) = self.options.hostname {
            buf.push_str("|h:");
            buf.push_str(hostname);
        }

        if let Some(message) = self.options.message {
            buf.push_str("|m:");
            buf.push_str(message);
        }

        buf
    }
}

impl<'a> ServiceCheck<'a> {
    pub(crate) fn new(stat: &'a str, val: ServiceStatus, options: ServiceCheckOptions<'a>) -> Self {
        ServiceCheck { stat, val, options }
    }
}

/// Represents priority levels for an event.
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum EventPriority {
    ///low
    Low,
    #[default]
    ///normal
    Normal,
}

impl EventPriority {
    /// convert to string
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            EventPriority::Low => "low",
            EventPriority::Normal => "normal",
        }
    }
}

/// Represents alert types for an event.
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum EventAlertType {
    #[default]
    /// info
    Info,
    /// warning
    Warning,
    /// error
    Error,
    ///success
    Success,
}

//
impl EventAlertType {
    /// convert to string
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            EventAlertType::Info => "info",
            EventAlertType::Warning => "warning",
            EventAlertType::Error => "error",
            EventAlertType::Success => "success",
        }
    }
}

// https://docs.datadoghq.com/developers/dogstatsd/datagram_shell/?tab=events
pub(crate) struct Event<'a> {
    title: &'a str,
    text: &'a str,
    timestamp: Option<u64>,
    hostname: Option<&'a str>,
    aggregation_key: Option<&'a str>,
    priority: Option<EventPriority>,
    source_type_name: Option<&'a str>,
    alert_type: Option<EventAlertType>,
}

impl Metric for Event<'_> {
    fn uses_namespace(&self) -> bool {
        false
    }

    fn metric_type_format(&self) -> String {
        let title_len = self.title.len().to_string();
        let text_len = self.text.len().to_string();
        let mut buf = String::with_capacity(
            self.title.len() + self.text.len() + title_len.len() + text_len.len() + 6,
        );
        buf.push_str("_e{");
        buf.push_str(&title_len);
        buf.push(',');
        buf.push_str(&text_len);
        buf.push_str("}:");
        buf.push_str(self.title);
        buf.push('|');
        buf.push_str(self.text);

        // Add optional fields if they are present
        if let Some(timestamp) = self.timestamp {
            buf.push_str("|d:");
            buf.push_str(&timestamp.to_string());
        }
        if let Some(hostname) = self.hostname {
            buf.push_str("|h:");
            buf.push_str(hostname);
        }
        if let Some(aggregation_key) = self.aggregation_key {
            buf.push_str("|k:");
            buf.push_str(aggregation_key);
        }
        if let Some(priority) = self.priority {
            buf.push_str("|p:");
            buf.push_str(priority.as_str());
        }
        if let Some(source_type_name) = self.source_type_name {
            buf.push_str("|s:");
            buf.push_str(source_type_name);
        }
        if let Some(alert_type) = self.alert_type {
            buf.push_str("|t:");
            buf.push_str(alert_type.as_str());
        }

        buf
    }
}

impl<'a> Event<'a> {
    pub(crate) fn new(title: &'a str, text: &'a str) -> Self {
        Event {
            title,
            text,
            timestamp: None,
            hostname: None,
            aggregation_key: None,
            priority: None,
            source_type_name: None,
            alert_type: None,
        }
    }

    pub(crate) fn with_timestamp(mut self, timestamp: u64) -> Self {
        self.timestamp = Some(timestamp);
        self
    }

    pub(crate) fn with_hostname(mut self, hostname: &'a str) -> Self {
        self.hostname = Some(hostname);
        self
    }

    pub(crate) fn with_aggregation_key(mut self, aggregation_key: &'a str) -> Self {
        self.aggregation_key = Some(aggregation_key);
        self
    }

    pub(crate) fn with_priority(mut self, priority: EventPriority) -> Self {
        self.priority = Some(priority);
        self
    }

    pub(crate) fn with_source_type_name(mut self, source_type_name: &'a str) -> Self {
        self.source_type_name = Some(source_type_name);
        self
    }

    pub(crate) fn with_alert_type(mut self, alert_type: EventAlertType) -> Self {
        self.alert_type = Some(alert_type);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_for_send_no_tags() {
        assert_eq!(
            &b"namespace.foo:1|c"[..],
            &format_for_send(
                &CountMetric::Incr("foo", 1),
                "namespace",
                &[] as &[String],
                &String::default().into_bytes()
            )[..]
        );
    }

    #[test]
    fn test_format_for_optional_value_in_increment() {
        assert_eq!(
            &b"namespace.foo:20|c"[..],
            &format_for_send(
                &CountMetric::Incr("foo", 20),
                "namespace",
                &[] as &[String],
                &String::default().into_bytes()
            )[..]
        );
    }

    #[test]
    fn test_format_for_send_no_namespace() {
        assert_eq!(
            &b"foo:1|c|#tag:1,tag:2"[..],
            &format_for_send(
                &CountMetric::Incr("foo", 1),
                "",
                ["tag:1", "tag:2"],
                &String::default().into_bytes()
            )[..]
        );
    }

    #[test]
    fn test_format_for_no_default_tags() {
        assert_eq!(
            &b"namespace.foo:1|c|#tag:1,tag:2,defaultag:3,seconddefault:4"[..],
            &format_for_send(
                &CountMetric::Incr("foo", 1),
                "namespace",
                ["tag:1", "tag:2"],
                &String::from("defaultag:3,seconddefault:4").into_bytes()
            )[..]
        );
    }

    #[test]
    fn test_format_for_send_everything() {
        assert_eq!(
            &b"namespace.foo:1|c|#tag:1,tag:2,defaultag:3,seconddefault:4"[..],
            &format_for_send(
                &CountMetric::Incr("foo", 1),
                "namespace",
                ["tag:1", "tag:2"],
                &String::from("defaultag:3,seconddefault:4").into_bytes()
            )[..]
        );
    }

    #[test]
    fn test_format_for_send_everything_omit_namespace() {
        assert_eq!(
            &b"_e{5,4}:title|text|#tag:1,tag:2"[..],
            &format_for_send(
                &Event::new("title", "text"),
                "namespace",
                ["tag:1", "tag:2"],
                &String::default().into_bytes()
            )[..]
        );
    }

    #[test]
    fn test_format_with_only_default_tags() {
        assert_eq!(
            &b"namespace.foo:1|c|#defaultag:3,seconddefault:4"[..],
            &format_for_send(
                &CountMetric::Incr("foo", 1),
                "namespace",
                &[] as &[String],
                &String::from("defaultag:3,seconddefault:4").into_bytes()
            )[..]
        );
    }

    #[test]
    fn test_count_incr_metric() {
        let metric = CountMetric::Incr("incr", 1);

        assert_eq!("incr:1|c", metric.metric_type_format());
    }

    #[test]
    fn test_count_decr_metric() {
        let metric = CountMetric::Decr("decr", 1);

        assert_eq!("decr:-1|c", metric.metric_type_format());
    }

    #[test]
    fn test_count_decr_by_value_metric() {
        let metric = CountMetric::Decr("decr", 35);

        assert_eq!("decr:-35|c", metric.metric_type_format());
    }

    #[test]
    fn test_count_decr_by_minimum_value_does_not_overflow() {
        let metric = CountMetric::Decr("decr", i64::MIN);

        assert_eq!("decr:9223372036854775808|c", metric.metric_type_format());
    }

    #[test]
    fn test_count_metric() {
        let metric = CountMetric::Arbitrary("arb", 54321);
        assert_eq!("arb:54321|c", metric.metric_type_format());
        let metric = CountMetric::Arbitrary("arb", -12345);
        assert_eq!("arb:-12345|c", metric.metric_type_format());
        let metric = CountMetric::Arbitrary("arb", 0);
        assert_eq!("arb:0|c", metric.metric_type_format());
    }

    #[test]
    fn test_time_metric() {
        let start = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let metric =
            TimeMetric::from_system_times("time", start, start + Duration::from_micros(900_999));
        assert_eq!("time:900|ms", metric.metric_type_format());
        let metric =
            TimeMetric::from_system_times("time", start, start + Duration::from_micros(999));
        assert_eq!("time:0|ms", metric.metric_type_format());
    }

    #[test]
    fn time_metric_reports_elapsed_milliseconds() {
        let start = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let end = start + Duration::from_secs(3601);
        let metric = TimeMetric::from_system_times("time", start, end);

        assert_eq!("time:3601000|ms", metric.metric_type_format());
    }

    #[test]
    fn time_metric_preserves_signed_milliseconds_if_wall_clock_moves_backwards() {
        let start = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let end = start - Duration::from_micros(1_900);
        let metric = TimeMetric::from_system_times("time", start, end);

        assert_eq!("time:-1|ms", metric.metric_type_format());
    }

    #[test]
    fn test_timing_metric() {
        let metric = TimingMetric::new("timing", 720);

        assert_eq!("timing:720|ms", metric.metric_type_format());
    }

    #[test]
    fn test_gauge_metric() {
        let metric = GaugeMetric::new("gauge", "12345");

        assert_eq!("gauge:12345|g", metric.metric_type_format());
    }

    #[test]
    fn test_histogram_metric() {
        let metric = HistogramMetric::new("histogram", "67890");

        assert_eq!("histogram:67890|h", metric.metric_type_format());
    }

    #[test]
    fn test_distribution_metric() {
        let metric = DistributionMetric::new("distribution", "67890");

        assert_eq!("distribution:67890|d", metric.metric_type_format());
    }

    #[test]
    fn test_set_metric() {
        let metric = SetMetric::new("set", "13579");

        assert_eq!("set:13579|s", metric.metric_type_format());
    }

    #[test]
    fn test_service_check() {
        let metric = ServiceCheck::new(
            "redis.can_connect",
            ServiceStatus::Warning,
            ServiceCheckOptions::default(),
        );

        assert_eq!("_sc|redis.can_connect|1", metric.metric_type_format());
    }

    #[test]
    fn test_service_check_with_timestamp() {
        let options = ServiceCheckOptions {
            timestamp: Some(1_234_567_890),
            ..Default::default()
        };
        let metric = ServiceCheck::new("redis.can_connect", ServiceStatus::Warning, options);

        assert_eq!(
            "_sc|redis.can_connect|1|d:1234567890",
            metric.metric_type_format()
        );
    }

    #[test]
    fn test_service_check_with_hostname() {
        let options = ServiceCheckOptions {
            hostname: Some("my_server.localhost"),
            ..Default::default()
        };
        let metric = ServiceCheck::new("redis.can_connect", ServiceStatus::Warning, options);

        assert_eq!(
            "_sc|redis.can_connect|1|h:my_server.localhost",
            metric.metric_type_format()
        );
    }

    #[test]
    fn test_service_check_with_message() {
        let options = ServiceCheckOptions {
            message: Some("Service is possibly down"),
            ..Default::default()
        };
        let metric = ServiceCheck::new("redis.can_connect", ServiceStatus::Warning, options);

        assert_eq!(
            "_sc|redis.can_connect|1|m:Service is possibly down",
            metric.metric_type_format()
        );
    }

    #[test]
    fn test_service_check_with_all() {
        let options = ServiceCheckOptions {
            timestamp: Some(1_234_567_890),
            hostname: Some("my_server.localhost"),
            message: Some("Service is possibly down"),
        };
        let metric = ServiceCheck::new("redis.can_connect", ServiceStatus::Warning, options);

        assert_eq!(
            "_sc|redis.can_connect|1|d:1234567890|h:my_server.localhost|m:Service is possibly down",
            metric.metric_type_format()
        );
    }

    #[test]
    fn test_event() {
        let metric = Event::new("Event Title", "Event Body - Something Happened");

        assert_eq!(
            "_e{11,31}:Event Title|Event Body - Something Happened",
            metric.metric_type_format()
        );
    }

    #[test]
    fn test_event_with_options() {
        let metric = Event::new("Event Title", "Event Body - Something Happened")
            .with_timestamp(1_638_480_000)
            .with_hostname("localhost")
            .with_aggregation_key("service_down")
            .with_priority(EventPriority::Normal)
            .with_source_type_name("monitoring")
            .with_alert_type(EventAlertType::Error);

        assert_eq!(
            "_e{11,31}:Event Title|Event Body - Something Happened|d:1638480000|h:localhost|k:service_down|p:normal|s:monitoring|t:error",
            metric.metric_type_format()
        );
    }
}

#[cfg(all(feature = "unstable", test))]
mod bench {
    extern crate test;

    use self::test::Bencher;
    use super::*;

    struct NullMetric;

    impl Metric for NullMetric {
        fn metric_type_format(&self) -> String {
            String::new()
        }
    }

    #[bench]
    fn bench_format_for_send(b: &mut Bencher) {
        let metric = NullMetric;

        b.iter(|| {
            format_for_send(
                &metric,
                "foo",
                &["bar", "baz"],
                &String::default().into_bytes(),
            );
        })
    }

    #[bench]
    fn bench_set_metric(b: &mut Bencher) {
        let metric = SetMetric {
            stat: "blahblahblah-blahblahblah",
            val: "valuel",
        };

        b.iter(|| metric.metric_type_format())
    }

    #[bench]
    fn bench_set_counter(b: &mut Bencher) {
        let metric = CountMetric::Incr("foo", 1);

        b.iter(|| metric.metric_type_format())
    }
}

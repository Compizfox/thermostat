use std::collections::HashMap;
use std::fmt::Write;

pub struct InfluxDBClient {
    url: String,
    database: String,
    username: Option<String>,
    password: Option<String>,
    client: reqwest::Client,
}

impl InfluxDBClient {
    pub fn new(
        url: String,
        database: String,
        username: Option<String>,
        password: Option<String>,
    ) -> Self {
        Self {
            url,
            database,
            username,
            password,
            client: reqwest::Client::new(),
        }
    }

    pub async fn write(
        &self,
        measurement: &str,
        fields: HashMap<&str, f64>,
    ) -> Result<reqwest::Response, reqwest::Error> {
        let body = fields.into_iter().enumerate().fold(
            format!("{measurement} "),
            |mut acc, (i, (key, value))| {
                if i > 0 {
                    acc.push(',');
                }
                write!(acc, "{key}={value}").unwrap();
                acc
            },
        );

        let mut request = self
            .client
            .post(self.url.clone() + "/write?db=" + &self.database);

        if let Some(username) = &self.username {
            request = request.basic_auth(username, self.password.as_ref())
        }

        request.body(body).send().await
    }
}

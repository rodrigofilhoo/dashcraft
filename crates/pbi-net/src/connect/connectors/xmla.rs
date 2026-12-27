//! Analysis Services / Power BI Semantic Model XMLA-over-HTTPS connector
//! (`AnalysisServices.Database`, `PowerBI.Dataflows`).

use std::sync::Arc;

use crate::connect::credentials::Credential;
use crate::connect::http::{HttpRequest, RetryPolicy, Transport, send_with_retry};
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};

pub const KIND_XMLA: &str = "AnalysisServices";

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Parses an XMLA SOAP `<rowset>` response into a [`Table`].
pub fn parse_xmla_rowset(xml: &str) -> Result<Table> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| ConnectorError::DataFormat(format!("invalid XMLA SOAP response: {e}")))?;

    // Check for SOAP Fault first.
    for node in doc.descendants() {
        if node.tag_name().name().eq_ignore_ascii_case("Fault") {
            let msg = node
                .descendants()
                .find(|n| {
                    let t = n.tag_name().name();
                    t.eq_ignore_ascii_case("faultstring") || t.eq_ignore_ascii_case("Error")
                })
                .and_then(|n| n.attribute("Description").or_else(|| n.text()))
                .unwrap_or("XMLA SOAP fault");
            return Err(ConnectorError::DataSource(msg.to_owned()));
        }
    }

    let mut col_names: Vec<String> = Vec::new();
    let mut raw_rows: Vec<Vec<(String, String)>> = Vec::new();

    for node in doc.descendants() {
        if node.tag_name().name() == "row" {
            let mut pairs = Vec::new();
            for child in node.children().filter(|c| c.is_element()) {
                let name = child.tag_name().name().to_owned();
                if !col_names.contains(&name) {
                    col_names.push(name.clone());
                }
                pairs.push((name, child.text().unwrap_or("").to_owned()));
            }
            raw_rows.push(pairs);
        }
    }

    let cols = col_names
        .iter()
        .map(|n| Column::new(n.clone(), DataType::Text))
        .collect();
    let rows = raw_rows
        .into_iter()
        .map(|pairs| {
            col_names
                .iter()
                .map(|c| {
                    pairs
                        .iter()
                        .find(|(k, _)| k == c)
                        .map(|(_, v)| Value::text(v.clone()))
                        .unwrap_or(Value::Null)
                })
                .collect()
        })
        .collect();

    Ok(Table::new(Schema::new(cols), rows))
}

/// Analysis Services / XMLA-over-HTTPS connector.
pub struct XmlaConnector {
    http: Arc<dyn Transport>,
    retry: RetryPolicy,
}

impl std::fmt::Debug for XmlaConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("XmlaConnector").finish_non_exhaustive()
    }
}

impl XmlaConnector {
    #[must_use]
    pub fn new(http: Arc<dyn Transport>) -> Self {
        Self {
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn normalize_endpoint(raw: &str) -> String {
        let t = raw.trim().trim_end_matches('/');
        if t.starts_with("powerbi://") {
            let rest = t.trim_start_matches("powerbi://");
            format!("https://{rest}")
        } else if t.starts_with("asazure://") {
            let rest = t.trim_start_matches("asazure://");
            format!("https://{rest}")
        } else if t.starts_with("http://") || t.starts_with("https://") {
            t.to_owned()
        } else {
            format!("https://{t}")
        }
    }

    fn soap_post(&self, url: &str, soap_body: &str, ctx: &Context<'_>) -> Result<Table> {
        let mut req = HttpRequest::get(url);
        req.method = "POST".into();
        req.body = Some(soap_body.as_bytes().to_vec());
        req = req
            .header("Content-Type", "text/xml; charset=utf-8")
            .header("Accept", "text/xml");
        req = match ctx.credential.as_ref() {
            Some(Credential::OAuth { access_token, .. }) => {
                req.header("Authorization", &format!("Bearer {access_token}"))
            }
            Some(Credential::Key { key }) => req.header("Authorization", &format!("Bearer {key}")),
            Some(Credential::UsernamePassword { username, password }) => {
                use base64::Engine as _;
                let tok = base64::engine::general_purpose::STANDARD
                    .encode(format!("{username}:{password}"));
                req.header("Authorization", &format!("Basic {tok}"))
            }
            _ => req,
        };
        let resp = send_with_retry(&*self.http, &req, &self.retry, &ctx.cancel, ctx.diagnostics)?;
        if resp.status >= 400 {
            return Err(ConnectorError::DataSource(format!(
                "XMLA HTTP {} from {url}",
                resp.status
            )));
        }
        let xml = String::from_utf8_lossy(&resp.body);
        parse_xmla_rowset(&xml)
    }

    fn discover(
        &self,
        url: &str,
        request_type: &str,
        catalog: Option<&str>,
        ctx: &Context<'_>,
    ) -> Result<Table> {
        let props = match catalog.filter(|c| !c.is_empty()) {
            Some(c) => format!(
                "<PropertyList><Catalog>{}</Catalog></PropertyList>",
                escape_xml(c)
            ),
            None => "<PropertyList/>".to_owned(),
        };
        let soap = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body>
    <Discover xmlns="urn:schemas-microsoft-com:xml-analysis">
      <RequestType>{}</RequestType>
      <Restrictions/>
      <Properties>{props}</Properties>
    </Discover>
  </soap:Body>
</soap:Envelope>"#,
            escape_xml(request_type)
        );
        self.soap_post(url, &soap, ctx)
    }

    fn execute_statement(
        &self,
        url: &str,
        catalog: Option<&str>,
        statement: &str,
        ctx: &Context<'_>,
    ) -> Result<Table> {
        let props = match catalog.filter(|c| !c.is_empty()) {
            Some(c) => format!(
                "<PropertyList><Catalog>{}</Catalog></PropertyList>",
                escape_xml(c)
            ),
            None => "<PropertyList/>".to_owned(),
        };
        let soap = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body>
    <Execute xmlns="urn:schemas-microsoft-com:xml-analysis">
      <Command><Statement>{}</Statement></Command>
      <Properties>{props}</Properties>
    </Execute>
  </soap:Body>
</soap:Envelope>"#,
            escape_xml(statement)
        );
        self.soap_post(url, &soap, ctx)
    }
}

impl Connector for XmlaConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_XMLA.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "Analysis Services (XMLA)".into(),
                category: "Database".into(),
                description: "SQL Server / Azure Analysis Services and Power BI XMLA endpoints"
                    .into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::Aad, AuthKind::OAuth, AuthKind::UsernamePassword],
            capabilities: Capabilities {
                direct_query: true,
                native_query: true,
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![
                ParamSpec {
                    key: "server".into(),
                    caption: "Server / XMLA Endpoint".into(),
                    required: true,
                    advanced: false,
                    sample: "powerbi://api.powerbi.com/v1.0/myorg/Workspace".into(),
                },
                ParamSpec {
                    key: "database".into(),
                    caption: "Database / Model".into(),
                    required: false,
                    advanced: false,
                    sample: "SalesModel".into(),
                },
            ],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let srv = params
            .get("server")
            .or_else(|| params.get("endpoint"))
            .map(|s| Self::normalize_endpoint(s))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ConnectorError::Expression("AnalysisServices requires 'server'".into())
            })?;
        Ok(DataSourceRef::new(KIND_XMLA, &srv))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let r = self.resource(params)?;
        let db = params.get("database").map(String::as_str);
        let _ = self.discover(&r.path, "DBSCHEMA_CATALOGS", db, ctx)?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let r = self.resource(params)?;
        let db = params.get("database").map(String::as_str);
        let tbl = self.discover(&r.path, "MDSCHEMA_CUBES", db, ctx)?;
        let children = tbl
            .rows
            .into_iter()
            .filter_map(|row| {
                let name = row.first()?.as_str()?.to_owned();
                Some(NavNode::leaf(&name, vec![name.clone()], ItemKind::Table))
            })
            .collect();
        Ok(NavNode::folder(
            "Analysis Services",
            vec![],
            ItemKind::Database,
            children,
        ))
    }

    fn schema(
        &self,
        _params: &ConnectionParams,
        _item: &[String],
        _ctx: &Context<'_>,
    ) -> Result<Schema> {
        Ok(Schema::new(vec![]))
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context<'_>,
    ) -> Result<ExecOutcome> {
        let r = self.resource(params)?;
        let db = params.get("database").map(String::as_str);
        let stmt = if let Some(q) = params.get("query").filter(|q| !q.trim().is_empty()) {
            q.clone()
        } else if let Some(cube) = req.item.last().filter(|s| !s.is_empty()) {
            format!("EVALUATE '{cube}'")
        } else {
            return Err(ConnectorError::Expression(
                "AnalysisServices execute requires a DAX/MDX query or cube/table name".into(),
            ));
        };
        let table = self.execute_statement(&r.path, db, &stmt, ctx)?;
        Ok(ExecOutcome {
            table,
            folded_steps: 0,
            native_query: Some(stmt),
            requests: 1,
            bytes: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::http::{HttpResponse, MockTransport};
    use crate::connect::query::QueryPlan;
    use std::collections::BTreeMap;

    #[test]
    fn xmla_parses_soap_rowset_and_executes_dax() {
        let mock = Arc::new(MockTransport {
            handler: Box::new(|_req| {
                Ok(HttpResponse {
                    status: 200,
                    headers: BTreeMap::new(),
                    body: br#"<?xml version="1.0"?>
                <soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
                  <soap:Body>
                    <ExecuteResponse xmlns="urn:schemas-microsoft-com:xml-analysis">
                      <return>
                        <root xmlns="urn:schemas-microsoft-com:xml-analysis:rowset">
                          <row><Region>Norte</Region><Total>123</Total></row>
                        </root>
                      </return>
                    </ExecuteResponse>
                  </soap:Body>
                </soap:Envelope>"#
                        .to_vec(),
                })
            }),
        });
        let conn = XmlaConnector::new(mock);
        let diag = Diagnostics::default();
        let ctx = Context {
            credential: Some(Credential::OAuth {
                access_token: "tok".into(),
                refresh_token: None,
                expires_at_unix: None,
            }),
            cancel: CancellationToken::default(),
            diagnostics: &diag,
        };
        let params: ConnectionParams = [
            (
                "server".into(),
                "powerbi://api.powerbi.com/v1.0/myorg/WS".into(),
            ),
            ("database".into(), "SalesModel".into()),
            ("query".into(), "EVALUATE 'Sales'".into()),
        ]
        .into_iter()
        .collect();
        let out = conn
            .execute(
                &params,
                &ExecRequest {
                    item: vec![],
                    plan: QueryPlan::default(),
                    row_limit: None,
                },
                &ctx,
            )
            .expect("xmla execute");
        assert_eq!(out.table.rows.len(), 1);
        assert_eq!(out.table.rows[0][0], Value::text("Norte"));
        assert_eq!(out.table.rows[0][1], Value::text("123"));
    }
}

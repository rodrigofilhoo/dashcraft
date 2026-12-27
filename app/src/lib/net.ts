import { commands, type Json } from './bindings'
import { describeOpError, hasBackend, NO_BACKEND } from './ops'

export type NetConnectorKind =
  | 'web'
  | 'odata'
  | 'sqlServer'
  | 'postgreSql'
  | 'mySql'
  | 'snowflake'
  | 'databricks'
  | 'bigQuery'
  | 'googleSheets'
  | 'sharePoint'
  | 'azureStorage'
  | 'dataverse'
  | 'analysisServices'
  | 'onelake'
  | 'dataflows'

export type CredentialScheme =
  | 'anonymous'
  | 'basic'
  | 'database'
  | 'windows'
  | 'oauth2'
  | 'sas'
  | 'apiKey'

export interface ConnectorCatalogEntry {
  id: string
  kind: NetConnectorKind
  name: string
  category: string
  description: string
  authModes: string[]
  capabilities: {
    supportsFolding: boolean
    supportsDirectQuery: boolean
    supportsNativeQuery: boolean
    supportsIncremental: boolean
  }
  params: {
    name: string
    label: string
    required: boolean
    placeholder: string
  }[]
}

export interface NetConnectorTestOut {
  ok: boolean
  latencyMs: number
  error?: string
}

export interface NavNodeDto {
  name: string
  itemPath: string[]
  kind: string
  isLeaf: boolean
  description?: string
}

export interface QueryFoldingInspectOut {
  status: 'folded' | 'partial' | 'notFolded' | 'unknown'
  foldedSteps: number
  totalSteps: number
  nativeQuery?: string
  breakReason?: string
}

export type OneLakeCategory =
  | 'all'
  | 'datasets'
  | 'datamarts'
  | 'lakehouses'
  | 'warehouses'
  | 'kql'
  | 'sqlDb'
  | 'warehouseSnapshots'

export interface NetConsent {
  connector: string
  endpointHost: string
  grantedAt: string
  grantedBy: string
}

export interface NetStatusOut {
  enabled: boolean
  allowHttp: boolean
  timeoutSeconds: number
  consents: NetConsent[]
  supportedConnectors: string[]
}

export interface NetConnectorTarget {
  kind: NetConnectorKind
  endpoint: string
  database?: string
  warehouse?: string
  httpPath?: string
  item?: string
  query?: string
}

export interface NetCredentialStatusOut {
  connectorId: string
  configured: boolean
  scheme?: string
  expiresAtUnix?: number
  needsRefresh: boolean
  googleOAuthClientConfigured: boolean
}

export interface NetOAuthGoogleLoginOut {
  signedIn: boolean
  connectorId: string
  expiresAtUnix?: number
}

export interface NetConnectorPreviewOut {
  connector: string
  label: string
  endpointHost: string
  mExpression: string
  hasCredential: boolean
  enabled: boolean
  consented: boolean
  blockers: string[]
  columns?: string[]
  rows?: unknown[][]
  foldable?: boolean
  nativeSqlPreview?: string
}

export interface NetConnectorImportOut {
  tableName: string
  connector: string
  endpointHost: string
  mExpression: string
  rowsFetched: number
  revision: number
}

export interface OneLakeItem {
  id: string
  name: string
  workspace: string
  category: OneLakeCategory
  endpoint: string
  description?: string
}

export interface NetPublishPreviewOut {
  workspaceName: string
  endpointHost: string
  modelName: string
  tableCount: number
  measureCount: number
  reportCount: number
  sensitivityLabel?: string
  payloadBytes: number
  enabled: boolean
  consented: boolean
  blockers: string[]
}

export interface NetPublishExecuteOut {
  workspaceName: string
  endpointHost: string
  status: number
  responseSummary: string
}

export interface SensitivityOut {
  docId: string
  labelId?: string
  labelName?: string
  description?: string
  revision?: number
}

export interface ChangeDetectionOut {
  docId: string
  enabled: boolean
  measure?: string
  refreshIntervalSeconds?: number
  revision?: number
}

export interface EnableLocalModelingOut {
  docId: string
  hasLocalModel: boolean
  convertedReports: number
  revision: number
}

export async function runRawOp<T>(id: string, params: Record<string, unknown> = {}): Promise<T> {
  if (!hasBackend) {
    throw new Error(NO_BACKEND)
  }
  const res = await commands.opsExecute(crypto.randomUUID(), id, params as unknown as Json)
  if (res.status === 'error') {
    throw new Error(describeOpError(res.error))
  }
  return res.data as unknown as T
}

export const netOps = {
  status: () => runRawOp<NetStatusOut>('net.status', {}),
  setSettings: (p: { enabled?: boolean; allowHttp?: boolean; timeoutSeconds?: number }) =>
    runRawOp<{ enabled: boolean; allowHttp: boolean; timeoutSeconds: number }>('net.settings.set', p),
  grantConsent: (connector: string, endpointHost: string) =>
    runRawOp<{ consents: NetConsent[] }>('net.consent.grant', { connector, endpointHost }),
  revokeConsent: (connector: string, endpointHost?: string) =>
    runRawOp<{ consents: NetConsent[] }>('net.consent.revoke', { connector, endpointHost }),
  setCredential: (connectorId: string, secret: string) =>
    runRawOp<{ connectorId: string; stored: boolean }>('net.credential.set', { connectorId, secret }),
  setStructuredCredential: (p: {
    connectorId: string
    sourceKey?: string
    scheme: CredentialScheme
    username?: string
    password?: string
    apiKey?: string
    accessToken?: string
    refreshToken?: string
  }) => runRawOp<{ connectorId: string; stored: boolean }>('net.credential.set', p),
  clearCredential: (connectorId: string, sourceKey?: string) =>
    runRawOp<{ connectorId: string; stored: boolean }>('net.credential.clear', {
      connectorId,
      sourceKey,
    }),
  credentialStatus: (connectorId: string, sourceKey?: string) =>
    runRawOp<NetCredentialStatusOut>('net.credential.status', {
      connectorId,
      sourceKey,
    }),
  googleOAuthLogin: (p: {
    clientId?: string
    clientSecret?: string
    saveClient?: boolean
    timeoutSeconds?: number
    targetUrl?: string
  }) => runRawOp<NetOAuthGoogleLoginOut>('net.oauth.google.login', p),
  catalog: () => runRawOp<{ connectors: ConnectorCatalogEntry[] }>('net.connector.catalog', {}),
  testConnector: (target: NetConnectorTarget) =>
    runRawOp<NetConnectorTestOut>('net.connector.test', { target }),
  navigateConnector: (target: NetConnectorTarget, path: string[] = []) =>
    runRawOp<{ nodes: NavNodeDto[] }>('net.connector.navigate', { target, path }),
  previewConnector: (target: NetConnectorTarget, fetchLive = false, rowLimit?: number) =>
    runRawOp<NetConnectorPreviewOut>('net.connector.preview', { target, fetchLive, rowLimit }),
  importConnector: (p: {
    docId: string
    tableName: string
    target: NetConnectorTarget
    fetchLive?: boolean
    storageMode?: 'import' | 'directQuery'
  }) => runRawOp<NetConnectorImportOut>('net.connector.import', p),
  inspectFolding: (p: { docId?: string; query?: string; stepName?: string; mExpression?: string }) =>
    runRawOp<QueryFoldingInspectOut>('query.folding.inspect', p),
  listGateways: () =>
    runRawOp<{ gateways: unknown[]; mappings: unknown[] }>('net.gateway.list', {}),
  setGateway: (p: { gateway?: unknown; mapping?: unknown }) =>
    runRawOp<{ saved: boolean; gatewayCount: number; mappingCount: number }>('net.gateway.set', p),
  browseOneLake: (p: { endpoint?: string; category?: OneLakeCategory }) =>
    runRawOp<{ endpointHost: string; items: OneLakeItem[] }>('net.onelake.browse', p),
  previewPublish: (p: { docId: string; workspaceName: string; endpoint?: string }) =>
    runRawOp<NetPublishPreviewOut>('net.publish.preview', p),
  executePublish: (p: { docId: string; workspaceName: string; endpoint?: string }) =>
    runRawOp<NetPublishExecuteOut>('net.publish.execute', p),
}

export const governanceOps = {
  getSensitivity: (docId: string) =>
    runRawOp<SensitivityOut>('model.sensitivity.get', { docId }),
  setSensitivity: (p: { docId: string; labelId?: string; labelName?: string; description?: string }) =>
    runRawOp<SensitivityOut>('model.sensitivity.set', p),
  getChangeDetection: (docId: string) =>
    runRawOp<ChangeDetectionOut>('model.changeDetection.get', { docId }),
  setChangeDetection: (p: { docId: string; enabled: boolean; measure?: string; refreshIntervalSeconds?: number }) =>
    runRawOp<ChangeDetectionOut>('model.changeDetection.set', p),
  enableLocalModeling: (docId: string) =>
    runRawOp<EnableLocalModelingOut>('model.enableLocalModeling', { docId }),
}

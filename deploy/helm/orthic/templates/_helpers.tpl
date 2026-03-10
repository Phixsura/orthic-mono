{{/*
Expand the name of the chart.
*/}}
{{- define "orthic.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" }}
{{- end }}

{{/*
Create a default fully qualified app name.
*/}}
{{- define "orthic.fullname" -}}
{{- if .Values.fullnameOverride }}
{{- .Values.fullnameOverride | trunc 63 | trimSuffix "-" }}
{{- else }}
{{- $name := default .Chart.Name .Values.nameOverride }}
{{- if contains $name .Release.Name }}
{{- .Release.Name | trunc 63 | trimSuffix "-" }}
{{- else }}
{{- printf "%s-%s" .Release.Name $name | trunc 63 | trimSuffix "-" }}
{{- end }}
{{- end }}
{{- end }}

{{/*
Create chart name and version as used by the chart label.
*/}}
{{- define "orthic.chart" -}}
{{- printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" | trunc 63 | trimSuffix "-" }}
{{- end }}

{{/*
Common labels
*/}}
{{- define "orthic.labels" -}}
helm.sh/chart: {{ include "orthic.chart" . }}
{{ include "orthic.selectorLabels" . }}
{{- if .Chart.AppVersion }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
{{- end }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end }}

{{/*
Selector labels
*/}}
{{- define "orthic.selectorLabels" -}}
app.kubernetes.io/name: {{ include "orthic.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{/*
Create the name of the service account to use
*/}}
{{- define "orthic.serviceAccountName" -}}
{{- if .Values.serviceAccount.create }}
{{- default (include "orthic.fullname" .) .Values.serviceAccount.name }}
{{- else }}
{{- default "default" .Values.serviceAccount.name }}
{{- end }}
{{- end }}

{{/*
Database URL - uses secret reference for password to avoid exposing in templates
*/}}
{{- define "orthic.databaseUrl" -}}
{{- if .Values.secrets.database.existingSecret }}
valueFrom:
  secretKeyRef:
    name: {{ .Values.secrets.database.existingSecret }}
    key: {{ .Values.secrets.database.urlKey }}
{{- else if .Values.secrets.database.url }}
value: {{ .Values.secrets.database.url | quote }}
{{- else if .Values.postgresql.enabled }}
value: "postgres://{{ .Values.postgresql.auth.username }}:$(DATABASE_PASSWORD)@{{ include "orthic.fullname" . }}-postgresql:5432/{{ .Values.postgresql.auth.database }}"
{{- end }}
{{- end }}

{{/*
Database password from PostgreSQL secret
*/}}
{{- define "orthic.databasePassword" -}}
valueFrom:
  secretKeyRef:
    name: {{ include "orthic.fullname" . }}-postgresql
    key: password
{{- end }}

{{/*
JWT Secret
*/}}
{{- define "orthic.jwtSecret" -}}
{{- if .Values.secrets.jwt.existingSecret }}
valueFrom:
  secretKeyRef:
    name: {{ .Values.secrets.jwt.existingSecret }}
    key: {{ .Values.secrets.jwt.secretKey }}
{{- else }}
valueFrom:
  secretKeyRef:
    name: {{ include "orthic.fullname" . }}-secrets
    key: jwt-secret
{{- end }}
{{- end }}

{{/*
Redis URL
*/}}
{{- define "orthic.redisUrl" -}}
{{- if .Values.redis.enabled }}
{{- if .Values.redis.auth.enabled -}}
value: "redis://:$(REDIS_PASSWORD)@{{ include "orthic.fullname" . }}-redis-master:6379"
{{- else -}}
value: "redis://{{ include "orthic.fullname" . }}-redis-master:6379"
{{- end }}
{{- end }}
{{- end }}

{{/*
Redis password from Bitnami Redis secret
*/}}
{{- define "orthic.redisPassword" -}}
valueFrom:
  secretKeyRef:
    name: {{ include "orthic.fullname" . }}-redis
    key: redis-password
{{- end }}

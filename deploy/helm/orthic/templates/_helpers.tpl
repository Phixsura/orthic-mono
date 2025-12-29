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
Database URL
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
value: "postgres://{{ .Values.postgresql.auth.username }}:{{ .Values.postgresql.auth.password }}@{{ include "orthic.fullname" . }}-postgresql:5432/{{ .Values.postgresql.auth.database }}"
{{- end }}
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
value: "redis://{{ include "orthic.fullname" . }}-redis-master:6379"
{{- end }}
{{- end }}

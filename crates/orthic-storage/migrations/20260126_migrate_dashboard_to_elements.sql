-- Migration: Convert dashboard storage from panels+rows to unified elements array
-- This migration transforms the JSONB content structure to Grafana-style unified elements

DO $$
DECLARE
    dashboard_record RECORD;
    content_json JSONB;
    panels JSONB;
    rows JSONB;
    elements JSONB;
    row_record JSONB;
    panel_record JSONB;
    panels_in_rows TEXT[];
    standalone_panels JSONB;
BEGIN
    -- Iterate through all dashboards
    FOR dashboard_record IN
        SELECT id, content FROM custom_dashboards
    LOOP
        content_json := dashboard_record.content;
        panels := COALESCE(content_json->'panels', '[]'::jsonb);
        rows := COALESCE(content_json->'rows', '[]'::jsonb);
        elements := '[]'::jsonb;
        panels_in_rows := ARRAY[]::TEXT[];

        RAISE NOTICE 'Migrating dashboard %: % panels, % rows',
            dashboard_record.id,
            jsonb_array_length(panels),
            jsonb_array_length(rows);

        -- Process rows in order (sorted by gridY)
        FOR row_record IN
            SELECT * FROM jsonb_array_elements(rows) ORDER BY (value->>'gridY')::int
        LOOP
            -- Add row element
            elements := elements || jsonb_build_object(
                'type', 'row',
                'id', row_record->>'id',
                'title', row_record->>'title',
                'collapsed', COALESCE((row_record->>'collapsed')::boolean, false)
            );

            -- Add panels in this row (if not collapsed)
            IF NOT COALESCE((row_record->>'collapsed')::boolean, false) THEN
                FOR panel_record IN
                    SELECT p.* FROM jsonb_array_elements(panels) p
                    WHERE p->>'id' = ANY(
                        SELECT jsonb_array_elements_text(row_record->'panelIds')
                    )
                LOOP
                    elements := elements || jsonb_build_object(
                        'type', 'panel',
                        'id', panel_record->>'id',
                        'data', panel_record
                    );
                    panels_in_rows := array_append(panels_in_rows, panel_record->>'id');
                END LOOP;
            ELSE
                -- Track panels even in collapsed rows
                panels_in_rows := panels_in_rows ||
                    ARRAY(SELECT jsonb_array_elements_text(row_record->'panelIds'));
            END IF;
        END LOOP;

        -- Add standalone panels (not in any row), sorted by Y position
        FOR panel_record IN
            SELECT p.* FROM jsonb_array_elements(panels) p
            WHERE p->>'id' != ALL(panels_in_rows)
            ORDER BY ((p->'gridPos'->>'y')::int)
        LOOP
            elements := elements || jsonb_build_object(
                'type', 'panel',
                'id', panel_record->>'id',
                'data', panel_record
            );
        END LOOP;

        -- Update dashboard with new structure
        UPDATE custom_dashboards
        SET content = jsonb_build_object(
            'time', content_json->'time',
            'elements', elements,
            'variables', COALESCE(content_json->'variables', '[]'::jsonb)
        )
        WHERE id = dashboard_record.id;

        RAISE NOTICE 'Dashboard % migrated: % elements created',
            dashboard_record.id,
            jsonb_array_length(elements);
    END LOOP;

    RAISE NOTICE 'Migration completed successfully';
END $$;

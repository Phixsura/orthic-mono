-- Rollback Migration: Restore dashboard storage from unified elements to panels+rows
-- This rollback script uses the _legacy_panels and _legacy_rows backup fields

DO $$
DECLARE
    dashboard_record RECORD;
    content_json JSONB;
BEGIN
    -- Iterate through all dashboards that have legacy backups
    FOR dashboard_record IN
        SELECT id, content FROM custom_dashboards
        WHERE content ? '_legacy_panels' AND content ? '_legacy_rows'
    LOOP
        content_json := dashboard_record.content;

        RAISE NOTICE 'Rolling back dashboard %', dashboard_record.id;

        -- Restore original structure
        UPDATE custom_dashboards
        SET content = jsonb_build_object(
            'time', content_json->'time',
            'panels', content_json->'_legacy_panels',
            'rows', content_json->'_legacy_rows',
            'variables', COALESCE(content_json->'variables', '[]'::jsonb)
        )
        WHERE id = dashboard_record.id;

        RAISE NOTICE 'Dashboard % rolled back successfully', dashboard_record.id;
    END LOOP;

    RAISE NOTICE 'Rollback completed successfully';
END $$;

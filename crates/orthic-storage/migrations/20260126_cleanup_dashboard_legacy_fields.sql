-- Cleanup Migration: Remove legacy backup fields from dashboard content
-- Run this ONLY after confirming the migration is successful and stable

DO $$
DECLARE
    dashboard_record RECORD;
    content_json JSONB;
BEGIN
    -- Remove _legacy_panels and _legacy_rows from all dashboards
    FOR dashboard_record IN
        SELECT id, content FROM custom_dashboards
        WHERE content ? '_legacy_panels' OR content ? '_legacy_rows'
    LOOP
        content_json := dashboard_record.content;

        RAISE NOTICE 'Cleaning up dashboard %', dashboard_record.id;

        -- Remove legacy fields
        UPDATE custom_dashboards
        SET content = content_json - '_legacy_panels' - '_legacy_rows'
        WHERE id = dashboard_record.id;
    END LOOP;

    RAISE NOTICE 'Cleanup completed successfully';
END $$;

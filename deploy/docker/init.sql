-- Orthic Platform Database Initialization
-- This script runs when the PostgreSQL container is first created

-- Enable required extensions
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- Grant permissions to the orthic user
-- (The database and user are already created by POSTGRES_DB/POSTGRES_USER env vars)

-- The application will handle schema migrations via SQLx
-- This file is for any additional initialization needed

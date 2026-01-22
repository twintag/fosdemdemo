# Architecture and Flow Diagrams

```
graph TB
    subgraph "Client Layer"
        Client[Flight SQL Client]
    end

    subgraph "Server Layer"
        FS[Flight SQL Server<br/>Port: 50051]
    end

    subgraph "DataFusion Session State"
        SS[Session State]
        AR[Analyzer Rules]
        OR[Optimizer Rules]
        QP[Query Planner]

        MSR[MinimalStorageRewriteRule<br/>API → Storage Names]
        FOR[FederationOptimizerRule<br/>Push-down Optimization]
        FQP[FederatedQueryPlanner<br/>Distributed Execution]

        SS --> AR
        SS --> OR
        SS --> QP
        AR --> MSR
        OR --> FOR
        QP --> FQP
    end

    subgraph "Federation Layer"
        FP1[SQLFederationProvider<br/>MySQL]
        FP2[SQLFederationProvider<br/>PostgreSQL]
        FP3[SQLFederationProvider<br/>SQLite]
    end

    subgraph "Database Connections"
        MySQL[(MySQL<br/>user_table)]
        PG[(PostgreSQL<br/>product_table)]
        SQLite[(SQLite<br/>order_table)]
    end

    Client -.->|Arrow Flight SQL Protocol| FS
    FS --> SS
    SS --> FP1
    SS --> FP2
    SS --> FP3
    FP1 --> MySQL
    FP2 --> PG
    FP3 --> SQLite

    style Client fill:#e1f5e1
    style FS fill:#e1e5f5
    style SS fill:#f5f5e1
    style MSR fill:#ffe1e1
    style FOR fill:#ffe1e1
    style FQP fill:#ffe1e1

```

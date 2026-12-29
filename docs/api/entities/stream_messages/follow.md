## FOLLOW

Return the messages of a STREAM that carry a header value.
NATS has no index on headers: each request reads a window of the STREAM, the client asks for the rest.


### URL

```
GET /api/connection/:connection_id/stream/:stream_name/messages/follow?header=<>&value=<>&seq_start=<>
```


### QUERY

- `header`  
name of the header, case-insensitive
- `value`  
exact value; one match is enough when the header has several values
- `seq_start`  
message sequence number to read from, 1 by default


### RESPONSE

```typescript

{
    messages: stream_message[],
    next: number,       // seq_start of the next request
    done: boolean       // the end of the STREAM is reached
}

```

[STREAM-MESSAGE](./def/stream-message.md)

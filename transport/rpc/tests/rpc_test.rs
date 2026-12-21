use std::{
  net::{IpAddr, Ipv4Addr, SocketAddr},
  time::Duration,
};

use hio::{current_net_core, spawn_local, time::sleep};
use hio_quic_plain::{DcidRoute, PlainCfg, PlainEndpoint, PlainMode, PlainStream};
use hio_rpc::{
  MsgKind, RpcClient, RpcErr, RpcFrame, RpcHandler, RpcResult, RpcServer, decode_msg, encode_msg,
  read_frame, write_frame,
};
use hio_trait::UdpDriver;

const SVC_ECHO: u32 = 1;
const METHOD_UNARY: u32 = 1;
const METHOD_SERVER_STREAM: u32 = 2;
const METHOD_CLIENT_STREAM: u32 = 3;
const METHOD_BIDI_STREAM: u32 = 4;
const METHOD_SLOW: u32 = 5;

#[derive(Debug, PartialEq, icode::Encode, icode::Decode)]
struct EchoReqV1 {
  text: String,
}

#[derive(Debug, Default, PartialEq, icode::Encode, icode::Decode)]
struct EchoReqV2 {
  text: String,
  #[icode(default = 7)]
  tag: u32,
}

#[derive(Debug, PartialEq, icode::Encode, icode::Decode)]
struct EchoResp {
  text: String,
  tag: u32,
}

#[derive(Clone)]
struct TestHandler;

impl<D: UdpDriver + 'static> RpcHandler<D> for TestHandler {
  async fn handle(&self, first: RpcFrame, mut stream: PlainStream<D>) -> RpcResult<()> {
    match (first.service_id, first.method_id) {
      (SVC_ECHO, METHOD_UNARY) => {
        // Demonstrates seamless v1 -> v2 field evolution via `#[icode(default)]`.
        let req: EchoReqV2 = decode_msg(&first.payload)?;
        let resp = encode_msg(&EchoResp {
          text: req.text,
          tag: req.tag,
        })?;
        write_frame(
          &mut stream,
          &RpcFrame {
            kind: MsgKind::RespOk,
            service_id: SVC_ECHO,
            method_id: METHOD_UNARY,
            err_code: 0,
            deadline_ms: None,
            hlc_ms: None,
            payload: resp,
          },
          true,
        )
        .await?;
      }
      (SVC_ECHO, METHOD_SERVER_STREAM) => {
        let req: EchoReqV1 = decode_msg(&first.payload)?;
        for idx in 0..3_u32 {
          let payload = encode_msg(&EchoResp {
            text: format!("{}-{idx}", req.text),
            tag: idx,
          })?;
          write_frame(
            &mut stream,
            &RpcFrame {
              kind: MsgKind::StreamItem,
              service_id: SVC_ECHO,
              method_id: METHOD_SERVER_STREAM,
              err_code: 0,
              deadline_ms: None,
              hlc_ms: None,
              payload,
            },
            false,
          )
          .await?;
        }
        write_frame(
          &mut stream,
          &RpcFrame {
            kind: MsgKind::StreamEnd,
            service_id: SVC_ECHO,
            method_id: METHOD_SERVER_STREAM,
            err_code: 0,
            deadline_ms: None,
            hlc_ms: None,
            payload: Vec::new(),
          },
          true,
        )
        .await?;
      }
      (SVC_ECHO, METHOD_CLIENT_STREAM) => {
        let mut count = 0_u32;
        let mut cur = first;
        loop {
          match cur.kind {
            MsgKind::StreamItem => count += 1,
            MsgKind::StreamEnd => break,
            _ => {}
          }
          let Some(next) = read_frame(&mut stream).await? else {
            break;
          };
          cur = next;
        }
        let resp = encode_msg(&EchoResp {
          text: String::from("sum"),
          tag: count,
        })?;
        write_frame(
          &mut stream,
          &RpcFrame {
            kind: MsgKind::RespOk,
            service_id: SVC_ECHO,
            method_id: METHOD_CLIENT_STREAM,
            err_code: 0,
            deadline_ms: None,
            hlc_ms: None,
            payload: resp,
          },
          true,
        )
        .await?;
      }
      (SVC_ECHO, METHOD_BIDI_STREAM) => {
        let mut cur = first;
        loop {
          if cur.kind == MsgKind::StreamEnd {
            write_frame(&mut stream, &cur, true).await?;
            break;
          }
          write_frame(&mut stream, &cur, false).await?;
          let Some(next) = read_frame(&mut stream).await? else {
            break;
          };
          cur = next;
        }
      }
      (SVC_ECHO, METHOD_SLOW) => {
        sleep(Duration::from_millis(250)).await;
      }
      _ => {}
    }
    Ok(())
  }
}

fn loopback() -> SocketAddr {
  SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)
}

#[hio::test]
async fn unary_streaming_evolution_large_payload_and_timeout() {
  let ep = PlainEndpoint::bind(
    current_net_core(),
    loopback(),
    PlainCfg::new(DcidRoute::new(0, 0)).with_mode(PlainMode::Crc32c),
  )
  .unwrap();
  let addr = ep.local_addr().unwrap();
  let srv = RpcServer::new(ep);
  let _srv_task = spawn_local(async move {
    let _ = srv.serve(TestHandler).await;
  });

  let cli_ep = PlainEndpoint::bind(
    current_net_core(),
    loopback(),
    PlainCfg::new(DcidRoute::new(0, 1)).with_mode(PlainMode::Crc32c),
  )
  .unwrap();
  let conn = cli_ep.connect(addr).await.unwrap();
  let client = RpcClient::new(conn);

  // Unary with v1 -> v2 field evolution (tag defaults to 7).
  let r: EchoResp = client
    .unary(
      SVC_ECHO,
      METHOD_UNARY,
      &EchoReqV1 {
        text: String::from("hello"),
      },
      Some(Duration::from_secs(2)),
    )
    .await
    .unwrap();
  assert_eq!(r.text, "hello");
  assert_eq!(r.tag, 7);

  // Large multi-packet unary payload (16 KiB).
  let big = "x".repeat(16 * 1024);
  let rb: EchoResp = client
    .unary(
      SVC_ECHO,
      METHOD_UNARY,
      &EchoReqV1 { text: big.clone() },
      Some(Duration::from_secs(2)),
    )
    .await
    .unwrap();
  assert_eq!(rb.text.len(), big.len());

  // Server-streaming.
  let mut ss = client.open_stream().unwrap();
  write_frame(
    &mut ss,
    &RpcFrame {
      kind: MsgKind::UnaryReq,
      service_id: SVC_ECHO,
      method_id: METHOD_SERVER_STREAM,
      err_code: 0,
      deadline_ms: None,
      hlc_ms: None,
      payload: encode_msg(&EchoReqV1 {
        text: String::from("s"),
      })
      .unwrap(),
    },
    true,
  )
  .await
  .unwrap();
  let mut items = Vec::new();
  while let Some(fr) = read_frame(&mut ss).await.unwrap() {
    if fr.kind == MsgKind::StreamEnd {
      break;
    }
    let item: EchoResp = decode_msg(&fr.payload).unwrap();
    items.push(item.text);
  }
  assert_eq!(items, vec!["s-0", "s-1", "s-2"]);

  // Client-streaming.
  let mut cs = client.open_stream().unwrap();
  for i in 0..3_u32 {
    write_frame(
      &mut cs,
      &RpcFrame {
        kind: MsgKind::StreamItem,
        service_id: SVC_ECHO,
        method_id: METHOD_CLIENT_STREAM,
        err_code: 0,
        deadline_ms: None,
        hlc_ms: None,
        payload: encode_msg(&EchoReqV1 {
          text: format!("c-{i}"),
        })
        .unwrap(),
      },
      false,
    )
    .await
    .unwrap();
  }
  write_frame(
    &mut cs,
    &RpcFrame {
      kind: MsgKind::StreamEnd,
      service_id: SVC_ECHO,
      method_id: METHOD_CLIENT_STREAM,
      err_code: 0,
      deadline_ms: None,
      hlc_ms: None,
      payload: Vec::new(),
    },
    true,
  )
  .await
  .unwrap();
  let cres = read_frame(&mut cs).await.unwrap().unwrap();
  let cresp: EchoResp = decode_msg(&cres.payload).unwrap();
  assert_eq!(cresp.tag, 3);

  // Bidi-streaming.
  let mut bs = client.open_stream().unwrap();
  for msg in ["one", "two"] {
    write_frame(
      &mut bs,
      &RpcFrame {
        kind: MsgKind::StreamItem,
        service_id: SVC_ECHO,
        method_id: METHOD_BIDI_STREAM,
        err_code: 0,
        deadline_ms: None,
        hlc_ms: None,
        payload: encode_msg(&EchoReqV1 {
          text: String::from(msg),
        })
        .unwrap(),
      },
      false,
    )
    .await
    .unwrap();
    let echoed = read_frame(&mut bs).await.unwrap().unwrap();
    let e: EchoReqV1 = decode_msg(&echoed.payload).unwrap();
    assert_eq!(e.text, msg);
  }
  write_frame(
    &mut bs,
    &RpcFrame {
      kind: MsgKind::StreamEnd,
      service_id: SVC_ECHO,
      method_id: METHOD_BIDI_STREAM,
      err_code: 0,
      deadline_ms: None,
      hlc_ms: None,
      payload: Vec::new(),
    },
    true,
  )
  .await
  .unwrap();
  assert_eq!(
    read_frame(&mut bs).await.unwrap().unwrap().kind,
    MsgKind::StreamEnd
  );

  // Deadline timeout.
  let timed: RpcResult<EchoResp> = client
    .unary(
      SVC_ECHO,
      METHOD_SLOW,
      &EchoReqV1 {
        text: String::from("slow"),
      },
      Some(Duration::from_millis(50)),
    )
    .await;
  assert_eq!(timed, Err(RpcErr::Timeout));
}

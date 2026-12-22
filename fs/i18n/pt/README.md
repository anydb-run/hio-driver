# hio_fs

Camada de sistema de arquivos assíncrono do hio.

Com uma única abertura, um par de transferências posicionadas e um conjunto de operações livres, cobre todos os requisitos que um motor de armazenamento impõe ao disco: leitura e escrita por deslocamento, três níveis de persistência, reserva de espaço, dicas de cache, criação de diretórios, renomeação e listagem.

Nenhuma compilação condicional por sistema operativo existe em toda a interface: a mesma chamada pode conduzir uma simulação em memória, bem como os backends kqueue, io_uring e IOCP.

As opções de abertura vinculam-se a um driver e devolvem diretamente um `File`. O `File` implementa o trait de arrendamento posicional, de modo que os auxiliares genéricos não precisam de indicar o tipo de driver específico.

O `DirectBufWriter` junta fatias de qualquer comprimento em setores inteiros para escrita em ficheiros abertos sem cache. O `FileBufReader` e o `FileBufWriter` emprestam apenas um bloco do pool de buffers a cada vez; quando o manipulo fica inativo, já não ocupa buffers.

O `send_file` só inicia transferência no kernel quando ficheiro e soquete pertencem ao mesmo driver; o `send_file_fallback` fornece transbordo via pool para backends sem sendfile.

Todos os parâmetros de caminho possuem ciclo de vida independente. Caminhos locais de vida curta podem ser entregues diretamente a qualquer operação, sem necessidade de prolongar o empréstimo do driver.

Por padrão, `std` está habilitado, oferecendo interfaces convenientes de `Path`/`OsString` com conversão mútua para `std::io::Error`; ao desativar, a compilação é feita com `no_std + alloc`, e os caminhos são passados via `PathArg`. `ext` habilita metadados estendidos, intervalos de trava, E/S dispersa-agrupada e operações de link; `watch` habilita `FileWatch`; ambos exigem `std`.

## Avaliação de desempenho

${ ./bench.md }

## Funcionalidades principais

- Driver como contexto: `OpenOpt::new(driver)` retém o driver, e `open` devolve diretamente um `File`; o `File` implementa simultaneamente `AsyncReadAtRent`, `AsyncWriteAtRent` e `AsDriverFile` — a leitura por deslocamento não avança o cursor, e vários leitores podem partilhar o mesmo manipulo.
- Três níveis de sincronização: `sync_data` só escreve dados, `sync_barrier` grava dados e metadados, `sync_all` vai até à cache de escrita do dispositivo (no macOS, `F_FULLFSYNC`).
- Justaposição automática de setores: o `DirectBufWriter` retém internamente um buffer alinhado a setores; ao encher um setor completo, grava imediatamente. Na `flush`, completa o último bloco conforme o `FlushMode` — preenchimento com zeros, ou leitura do setor original para preservar os bytes de cauda. Na via quente não há alocação na heap.
- Leitura/escrita em streaming com pool: `FileBufReader` e `FileBufWriter` emprestam blocos sob demanda de [BufPool](https://docs.rs/hio_buf); ao esvaziar, devolvem imediatamente; handles ociosos não consomem memória.
- Cópia zero sem dependências cruzadas: o `send_file` só impõe `SendFileDriver`, `AsDriverFile` e `AsDriverSock`, valida primeiro que ficheiro e soquete vêm do mesmo driver, depois delega ao backend para acionar `sendfile`, `SPLICE` ou `TransmitFile`; o pacote, assim, não depende de nenhum pacote de protocolos de rede.
- Propriedade linear do handle: `close` consome o handle e aguarda o encerramento assíncrono do driver; o destrutor, via `file_drop`, liberta o handle de forma síncrona na thread de chamada, com zero alocação e sem dependência de executor.

## Layout dos arquivos

- `src/error.rs`: variantes `Io`, `InvalidSectorSize`, `DriverMismatch` de `FsError`, o alias `Result` e a conversão para `std::io::Error`.
- `src/opt.rs`: construtor encadeado de `OpenOpt`, cobrindo leitura/escrita, criação, criação exclusiva, truncamento, anexação, escrita direta, sem cache e bits de permissão.
- `src/file.rs`: abertura, transferências posicionadas, leitura com preenchimento e escrita com esvaziamento, sincronização, truncamento, reserva, dicas, metadados e fecho do `File`.
- `src/op.rs`: funções livres para leitura/escrita de ficheiros inteiros e gestão de diretórios, que recebem driver e caminho.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` e `DEFAULT_MAX_INFLIGHT_COST`, limitando bytes em trânsito por categoria de E/S.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` e `FileBufWriter`, com laço compartilhado de retentativa por interrupção e buffer.
- `src/ext.rs`: operações estendidas sob o recurso `ext`, incluindo timestamp, inode, intervalos de trava e links hard, links simbólicos.
- `src/watch.rs`: `FileWatch` sob o recurso `watch`, restringindo a monitorização de diretórios a um único nome de arquivo.
- `src/send_file.rs`: `send_file` e `send_file_fallback`.
- `examples/fs_direct.rs`: demonstração completa de escrita sem cache de fragmentos de tamanho ímpar e leitura de verificação via leitor em pool.

## Uso e interface

O seguinte exemplo completo e executável corresponde a `examples/fs_direct.rs`:

```rust
//! Grava fragmentos de tamanho ímpar em um arquivo não bufferizado por meio de um gravador alinhado a setores e os lê de volta por meio de um leitor com pool.
//!
//! O backend simulado mantém o exemplo inteiro em memória, portanto não é necessário tocar descritores reais para executá-lo em qualquer ambiente. Cada future é
//! impulsionado pelo pequeno laço abaixo, sem necessidade de um crate de executor.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Tamanhos dos fragmentos entregues ao gravador, todos desalinhados em relação a setores.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Diretório onde o exemplo grava.
const DIR: &str = "/demo";

/// Envia polling em `fut` entre os passos do laço, impulsionando-o até a conclusão.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Antes que o backend declare suporte, o backend simulado rejeita aberturas não bufferizadas.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmentos de qualquer tamanho são concatenados em streaming para formar setores completos.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Remove o preenchimento a zero do último setor, restabelecendo o tamanho lógico.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Lê de volta uma vez por meio de um bloco do pool, obtendo exatamente aqueles bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Interface

### Abertura

Cada método de `OpenOpt` consome e devolve o construtor; `open` empresta o construtor para concluir a abertura. `direct(true)` exige que o backend ative nativamente a transferência sem cache; se o dispositivo não o suportar, a abertura falha diretamente em vez de regressar silenciosamente para a cache de páginas, pelo que o ramo de degradação do chamador é sempre alcançável.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` extrai o `hio_trait::OpenOpt` subjacente; `driver` extrai o driver vinculado.

### Transferência posicional e gestão de armazenamento

`File::read_at` e `write_at` disparam cada um uma única transferência, retornando o número real de bytes e o buffer. `read_exact_at` e `write_all_at` itera internamente, a cada iteração entregando apenas o trecho ainda não processado como uma vista do mesmo buffer, sem copiar bytes em nenhum momento. `readv_at` e `writev_at` exigem que o driver implemente `FsExtDriver`, aceitam buffers disperso-agrupados e são chamados via `&self`; `read_to_end(off, prealloc_max)` lê do deslocamento especificado até o fim do arquivo.

`sync_data`, `sync_barrier` e `sync_all` correspondem a três níveis de persistência; `set_len` trunca ou estende, `allocate` reserva espaço sem estender o ficheiro, `advise` indica o padrão de acesso, `stat` lê metadados, `close` consome o handle e aguarda a libertação; o destrutor, via `file_drop`, restitui de forma síncrona, e nenhum dos dois caminhos provoca fuga de descritores.

`File::open` abre em modo somente leitura; `File::create` abre para escrita com truncamento; `File::from_raw` assume o manipulo já aberto pelo backend.

### Agendamento de E/S

`IoSched` limita bytes em trânsito por `IoClass` e `IoOpKind`; solicitações que excedem o orçamento são suspensas primeiro e só são liberadas após as E/S concluídas devolverem a cota.

- `new(max_inflight_cost)` e `with_default` criam o agendador; `DEFAULT_MAX_INFLIGHT_COST` é 4 MiB.
- `acquire` retorna `IoPermitFut`; ao obter `IoPermit`, a operação pode ser iniciada.
- `read_at`, `write_at`, `readv_at` e `writev_at` executam as transferências de ponto fixo correspondentes dentro dos limites permitidos. Os quatro recebem apenas `&File<D>`, e leituras/escritas com deslocamentos diferentes no mesmo descritor podem ocorrer simultaneamente; `readv_at` e `writev_at` também exigem o `FsExtDriver`.
- `set_share`, `share` e `set_class_cfg` ajustam a cota e os parâmetros de custo de cada categoria de E/S.

### Operações estendidas

Ao habilitar `ext`, `hio_fs::ext` fornece `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` e `unsafe fn from_raw`. Intervalos de trava e operações de link exigem `FsExtDriver`.

Ao habilitar `watch`, `FileWatch::open` recebe o driver, o caminho e um `WatchFilter`; `next` grava eventos de diretório em um `Vec<DirEvent>` fornecido pelo chamador; `close` libera a monitorização.

### Escrita por setores

`DirectBufWriter::new` usa setores de 4 KB; `with_sector` aceita qualquer potência de 2 ≥ 4 KB, e valores inválidos devolvem `FsError::InvalidSectorSize`.

`write` aceita fatias de qualquer comprimento; ao encher um setor, grava imediatamente. `flush` completa o último bloco e permite continuar a escrever; `close` completa, truncar se necessário para o comprimento escrito e fecha. Se a escrita falhar, o setor permanece retido internamente; a próxima `write` ou `flush` tenta primeiro, e o chamador não precisa de submeter novamente.

`flush_mode` escolhe o método de preenchimento: `FlushMode::ZeroPad` só zera, `FlushMode::ReadModifyWrite` lê primeiro o setor original para preservar bytes já armazenados após o fim lógico. `sync_on_flush` faz com que cada gravação chegue à cache de escrita do dispositivo. `exact_len` faz com que o comprimento do ficheiro seja igual ao comprimento lógico escrito, só é efetivo em preenchimento com zeros — a leitura-modificação-escrita serve precisamente para preservar a cauda do setor.

### Leitura/escrita em streaming via pool

`FileBufReader::new` usa blocos de 64 KB; `with_class` especifica o `SizeClass`. `fill_buf` empresta a janela atual, `consume` devolve o prefixo, `read` e `read_exact` copiam diretamente para a fatia do chamador. Quando a janela se esvazia, devolve o buffer imediatamente; `release_idle` devolve à pool também janelas não totalmente lidas, reverte o deslocamento do ficheiro para os bytes não lidos, e a próxima leitura os recupera.

`FileBufWriter::new` e `with_class` têm o mesmo uso. `write_all` retém bytes em blocos do pool; ao encher, submete; `flush` submete os bytes restantes e devolve o buffer. Leituras curtas retomam do deslocamento onde pararam; `Interrupted` é repetido internamente, e o bloco de buffer não é reemprestado por isso.

Para ficheiros sem cache, use `DirectBufWriter`: um escritor via pool pode, na `flush`, submeter um comprimento inferior a um setor.

### Transferência de ficheiros sem cópia

`send_file` aceita `AsDriverFile` e `AsDriverSock`, valida que ambos pertencem ao mesmo driver e depois inicia transferências no kernel em loop até ao comprimento solicitado ou ao fim do ficheiro, devolvendo o número real de bytes transferidos.

`send_file_fallback` destina-se a transferências com apenas `AsyncWriteRent`: empresta blocos de 64 KB do pool, lê e escreve de imediato, devolvendo o bloco a cada submissão. A cada leitura, a gama gravável estreita-se ao intervalo solicitado; o driver não lê além do intervalo.

### Operações livres

`read` lê o ficheiro inteiro; `write` sobrepõe o ficheiro inteiro; `metadata` lê os metadados do caminho; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` e `read_dir` correspondem a operações de diretório com o mesmo nome; `list_file_li` devolve apenas os nomes de ficheiros regulares no diretório.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }

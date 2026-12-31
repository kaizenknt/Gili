using System.Windows.Media.Imaging;
using Windows.Media.Control;
using Windows.Storage.Streams;

namespace Ilha.Servicos;

public record MediaInfo(string Titulo, string Artista, BitmapImage? Capa, bool Tocando);

/// <summary>
/// Lê o que está tocando no Windows (Spotify, YouTube no navegador, players etc.)
/// pela mesma API que alimenta os controles de mídia do sistema.
/// </summary>
public sealed class MediaService
{
    private GlobalSystemMediaTransportControlsSessionManager? _gerenciador;
    private GlobalSystemMediaTransportControlsSession? _sessao;
    private string _chaveCapa = "";
    private BitmapImage? _capaEmCache;

    /// <summary>Disparado com a mídia atual, ou null quando nada está tocando.</summary>
    public event Action<MediaInfo?>? Mudou;

    public async Task IniciarAsync()
    {
        _gerenciador = await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
        _gerenciador.CurrentSessionChanged += (_, _) => TrocarSessao();
        TrocarSessao();
    }

    private void TrocarSessao()
    {
        if (_sessao != null)
        {
            _sessao.MediaPropertiesChanged -= AoMudarPropriedades;
            _sessao.PlaybackInfoChanged -= AoMudarReproducao;
        }

        _sessao = _gerenciador?.GetCurrentSession();

        if (_sessao != null)
        {
            _sessao.MediaPropertiesChanged += AoMudarPropriedades;
            _sessao.PlaybackInfoChanged += AoMudarReproducao;
        }

        _ = AtualizarAsync();
    }

    private void AoMudarPropriedades(GlobalSystemMediaTransportControlsSession s, MediaPropertiesChangedEventArgs a)
        => _ = AtualizarAsync();

    private void AoMudarReproducao(GlobalSystemMediaTransportControlsSession s, PlaybackInfoChangedEventArgs a)
        => _ = AtualizarAsync();

    private async Task AtualizarAsync()
    {
        try
        {
            var sessao = _sessao;
            if (sessao == null)
            {
                Mudou?.Invoke(null);
                return;
            }

            var props = await sessao.TryGetMediaPropertiesAsync();
            if (props == null || string.IsNullOrWhiteSpace(props.Title))
            {
                Mudou?.Invoke(null);
                return;
            }

            bool tocando = sessao.GetPlaybackInfo()?.PlaybackStatus
                           == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing;

            // Só relê a capa quando a música muda.
            string chave = props.Title + "|" + props.Artist;
            if (chave != _chaveCapa)
            {
                _chaveCapa = chave;
                _capaEmCache = props.Thumbnail != null ? await LerCapaAsync(props.Thumbnail) : null;
            }

            Mudou?.Invoke(new MediaInfo(props.Title, props.Artist ?? "", _capaEmCache, tocando));
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private static async Task<BitmapImage?> LerCapaAsync(IRandomAccessStreamReference referencia)
    {
        try
        {
            using var origem = await referencia.OpenReadAsync();
            using var leitura = origem.AsStreamForRead();
            var memoria = new MemoryStream();
            await leitura.CopyToAsync(memoria);
            memoria.Position = 0;

            var imagem = new BitmapImage();
            imagem.BeginInit();
            imagem.CacheOption = BitmapCacheOption.OnLoad;
            imagem.DecodePixelWidth = 128;
            imagem.StreamSource = memoria;
            imagem.EndInit();
            imagem.Freeze(); // permite usar a imagem na thread da interface
            return imagem;
        }
        catch
        {
            return null;
        }
    }

    public async void TocarPausar()
    {
        try { if (_sessao != null) await _sessao.TryTogglePlayPauseAsync(); }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    public async void Proxima()
    {
        try { if (_sessao != null) await _sessao.TrySkipNextAsync(); }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    public async void Anterior()
    {
        try { if (_sessao != null) await _sessao.TrySkipPreviousAsync(); }
        catch (Exception ex) { Registro.Erro(ex); }
    }
}

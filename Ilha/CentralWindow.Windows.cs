using System.Diagnostics;
using System.Windows;
using System.Windows.Controls;
using Ilha.Otimizacao;

namespace Ilha;

/// <summary>Página "Windows" da Central: ligar e desligar recursos, programas de inicialização e apps removidos.</summary>
public partial class CentralWindow
{
    private readonly List<(CheckBox Caixa, Recurso Recurso, bool Antes)> _caixasDeRecursos = new();
    private readonly List<(CheckBox Caixa, ProgramaDeInicio Programa)> _caixasDeInicio = new();

    private void MontarPaginaWindows()
    {
        try
        {
            MontarRecursos();
            MontarInicio();
            MontarAppsRemovidos();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private void MontarRecursos()
    {
        ListaRecursos.Children.Clear();
        _caixasDeRecursos.Clear();

        foreach (var grupo in RecursosDoWindows.Todos.GroupBy(r => r.Grupo))
        {
            var itens = new StackPanel();
            itens.Children.Add(new TextBlock { Text = grupo.Key, Style = (Style)FindResource("Secao"), Margin = new Thickness(0, 0, 0, 6) });
            foreach (var recurso in grupo)
            {
                bool ligado = RecursosDoWindows.Ligado(recurso);
                string detalhe = recurso.Descricao + (recurso.Padrao ? "" : "  (No Windows original vem desligado.)")
                               + (recurso.Aviso != null ? "  " + recurso.Aviso : "");
                var caixa = new CheckBox { Content = recurso.Nome, Tag = detalhe, IsChecked = ligado };
                caixa.Click += (_, _) => MudouRecurso();
                itens.Children.Add(caixa);
                _caixasDeRecursos.Add((caixa, recurso, ligado));
            }
            ListaRecursos.Children.Add(new Border { Style = (Style)FindResource("Cartao"), Child = itens });
        }
    }

    private void MontarInicio()
    {
        ListaInicio.Children.Clear();
        _caixasDeInicio.Clear();
        var programas = ProgramasDeInicio.Listar();
        if (programas.Count == 0)
        {
            ListaInicio.Children.Add(new TextBlock { Text = "Nenhum programa abre junto com o Windows.", Style = (Style)FindResource("Dica") });
            return;
        }
        foreach (var programa in programas)
        {
            var caixa = new CheckBox
            {
                Content = programa.Nome, IsChecked = programa.Ligado, ToolTip = programa.Comando,
            };
            caixa.Click += (_, _) => MudouRecurso();
            ListaInicio.Children.Add(caixa);
            _caixasDeInicio.Add((caixa, programa));
        }
    }

    private void MontarAppsRemovidos()
    {
        ListaAppsRemovidos.Children.Clear();
        foreach (var (nome, id) in RecursosDoWindows.AppsRemovidos)
        {
            var botao = new Button
            {
                Content = nome, Style = (Style)FindResource("Botao"), Margin = new Thickness(0, 0, 8, 8),
                Padding = new Thickness(12, 6, 12, 6), ToolTip = "Abrir a página do app na Microsoft Store",
            };
            botao.Click += (_, _) =>
            {
                try
                {
                    Process.Start(new ProcessStartInfo("ms-windows-store://pdp/?ProductId=" + id) { UseShellExecute = true });
                    Status($"Abri a página de {nome} na Loja: clique em Instalar.");
                }
                catch (Exception ex)
                {
                    Registro.Erro(ex);
                    Status("Não consegui abrir a Loja: " + ex.Message);
                }
            };
            ListaAppsRemovidos.Children.Add(botao);
        }
    }

    /// <summary>Alguma chave desta página está diferente do que está valendo no Windows?</summary>
    private bool _haMudancasDeRecursos;

    private void MudouRecurso()
    {
        _haMudancasDeRecursos = _caixasDeRecursos.Any(c => (c.Caixa.IsChecked == true) != c.Antes)
                             || _caixasDeInicio.Any(c => (c.Caixa.IsChecked == true) != c.Programa.Ligado);
        TxtStatus.Text = "";
        MostrarAviso();
    }

    private async void RestaurarRecursos_Click(object sender, RoutedEventArgs e)
    {
        var resposta = MessageBox.Show(this,
            "Voltar todas as opções desta página ao padrão do Windows original?\n\n" +
            "Widgets, Copilot, sugestões, telemetria e o resto voltam a ficar ligados. " +
            "Os programas de inicialização e os apps removidos não mudam.",
            "Voltar ao padrão do Windows", MessageBoxButton.YesNo, MessageBoxImage.Question);
        if (resposta != MessageBoxResult.Yes) return;
        foreach (var (caixa, recurso, _) in _caixasDeRecursos) caixa.IsChecked = recurso.Padrao;
        await AplicarRecursosAsync();
    }

    private async Task AplicarRecursosAsync()
    {
        _haMudancasDeRecursos = false;
        var paraAdmin = new List<string>();
        int mudancas = 0;

        foreach (var (caixa, recurso, antes) in _caixasDeRecursos)
        {
            bool agora = caixa.IsChecked == true;
            if (agora == antes) continue;
            mudancas++;
            RecursosDoWindows.Definir(recurso, agora, comoAdmin: false); // a parte deste usuário
            if (recurso.PrecisaAdmin) paraAdmin.Add(recurso.Id + "=" + (agora ? "1" : "0"));
        }
        foreach (var (caixa, programa) in _caixasDeInicio)
        {
            bool agora = caixa.IsChecked == true;
            if (agora == programa.Ligado) continue;
            mudancas++;
            if (programa.PrecisaAdmin) paraAdmin.Add("inicio:" + programa.Codigo + "=" + (agora ? "1" : "0"));
            else ProgramasDeInicio.Definir(programa, agora);
        }

        if (mudancas == 0)
        {
            Status("Nada mudou nesta página.");
            return;
        }

        if (paraAdmin.Count > 0)
        {
            Status("Aplicando... confirme a permissão de administrador.");
            try
            {
                if (Environment.ProcessPath is { } exe)
                {
                    using var processo = Process.Start(new ProcessStartInfo(exe, "--recursos \"" + string.Join(";", paraAdmin) + "\"")
                    { UseShellExecute = true, Verb = "runas" });
                    if (processo != null) await processo.WaitForExitAsync();
                }
            }
            catch (System.ComponentModel.Win32Exception)
            {
                Status("Sem a permissão de administrador, só as opções deste usuário foram aplicadas.");
                MontarPaginaWindows();
                return;
            }
            catch (Exception ex)
            {
                Registro.Erro(ex);
            }
        }

        MontarPaginaWindows(); // lê tudo de novo, para mostrar o que realmente ficou
        Status($"{mudancas} mudança(s) aplicada(s). Algumas só valem depois de sair e entrar na conta ou reiniciar.");
    }
}
